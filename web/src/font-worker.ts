import init, {
  encode_current_font,
  export_current_font,
  import_font,
  load_project,
} from "./wasm-pkg/sigma_wasm.js";
import type { FontWorkerRequest, FontWorkerResponse } from "./font-worker-client";

interface WorkerScope {
  onmessage: ((event: MessageEvent<FontWorkerRequest>) => void) | null;
  postMessage: (message: FontWorkerResponse, transfer?: ArrayBuffer[]) => void;
}

const scope = self as unknown as WorkerScope;
let ready: Promise<void> | null = null;
let chain: Promise<unknown> = Promise.resolve();

function ensureReady(): Promise<void> {
  if (!ready) {
    ready = init().then(() => undefined);
  }
  return ready;
}

function exactBuffer(bytes: Uint8Array): ArrayBuffer {
  const copy = new Uint8Array(bytes);
  return copy.buffer;
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

async function handle(request: FontWorkerRequest): Promise<void> {
  try {
    await ensureReady();
    if (request.kind === "import_font") {
      const summaryJson = import_font(new Uint8Array(request.bytes), request.faceIndex);
      const projectBytes = exactBuffer(encode_current_font());
      scope.postMessage(
        {
          id: request.id,
          ok: true,
          kind: "import_font",
          summaryJson,
          projectBytes,
        },
        [projectBytes],
      );
      return;
    }
    load_project(new Uint8Array(request.projectBytes));
    const fontBytes = exactBuffer(export_current_font(request.format));
    scope.postMessage(
      { id: request.id, ok: true, kind: "export_font", fontBytes },
      [fontBytes],
    );
  } catch (error) {
    scope.postMessage({ id: request.id, ok: false, error: errorMessage(error) });
  }
}

scope.onmessage = (event: MessageEvent<FontWorkerRequest>) => {
  const run = (): Promise<void> => handle(event.data);
  chain = chain.then(run, run);
};
