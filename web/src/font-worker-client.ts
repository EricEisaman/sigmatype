export type FontWorkerRequest =
  | { id: number; kind: "import_font"; bytes: ArrayBuffer; faceIndex: number }
  | { id: number; kind: "export_font"; projectBytes: ArrayBuffer; format: string };

export type FontWorkerResponse =
  | {
      id: number;
      ok: true;
      kind: "import_font";
      summaryJson: string;
      projectBytes: ArrayBuffer;
    }
  | { id: number; ok: true; kind: "export_font"; fontBytes: ArrayBuffer }
  | { id: number; ok: false; error: string };

interface PendingRequest {
  resolve: (response: FontWorkerResponse) => void;
  reject: (error: Error) => void;
}

let worker: Worker | null = null;
let nextId = 1;
let queue: Promise<unknown> = Promise.resolve();
const pending = new Map<number, PendingRequest>();

function exactBuffer(bytes: Uint8Array): ArrayBuffer {
  const copy = new Uint8Array(bytes);
  return copy.buffer;
}

function failAllPending(message: string): void {
  const error = new Error(message);
  for (const request of pending.values()) {
    request.reject(error);
  }
  pending.clear();
  worker = null;
}

function ensureWorker(): Worker {
  if (worker) {
    return worker;
  }
  const created = new Worker(new URL("./font-worker.ts", import.meta.url), {
    type: "module",
    name: "sigmatype-font-worker",
  });
  created.onmessage = (event: MessageEvent<FontWorkerResponse>) => {
    const response = event.data;
    const request = pending.get(response.id);
    if (!request) {
      return;
    }
    pending.delete(response.id);
    request.resolve(response);
  };
  created.onerror = (event: ErrorEvent) => {
    failAllPending("font worker failed: " + (event.message || "unknown worker error"));
  };
  created.onmessageerror = () => {
    failAllPending("font worker message could not be decoded");
  };
  worker = created;
  return created;
}

function send(
  message: FontWorkerRequest,
  transfer: ArrayBuffer[],
): Promise<FontWorkerResponse> {
  return new Promise<FontWorkerResponse>((resolve, reject) => {
    pending.set(message.id, { resolve, reject });
    try {
      ensureWorker().postMessage(message, transfer);
    } catch (error) {
      pending.delete(message.id);
      reject(error instanceof Error ? error : new Error(String(error)));
    }
  });
}

function request(
  message: FontWorkerRequest,
  transfer: ArrayBuffer[],
): Promise<FontWorkerResponse> {
  const run = (): Promise<FontWorkerResponse> => send(message, transfer);
  const result = queue.then(run, run);
  queue = result.then(
    () => undefined,
    () => undefined,
  );
  return result;
}

export async function importFontInWorker(
  bytes: Uint8Array,
  faceIndex: number,
): Promise<{ summaryJson: string; projectBytes: Uint8Array }> {
  const buffer = exactBuffer(bytes);
  const response = await request(
    { id: nextId++, kind: "import_font", bytes: buffer, faceIndex },
    [buffer],
  );
  if (!response.ok) {
    throw new Error(response.error);
  }
  if (response.kind !== "import_font") {
    throw new Error("font worker returned the wrong response for import_font");
  }
  return {
    summaryJson: response.summaryJson,
    projectBytes: new Uint8Array(response.projectBytes),
  };
}

export async function exportFontInWorker(
  projectBytes: Uint8Array,
  format: string,
): Promise<Uint8Array> {
  const buffer = exactBuffer(projectBytes);
  const response = await request(
    { id: nextId++, kind: "export_font", projectBytes: buffer, format },
    [buffer],
  );
  if (!response.ok) {
    throw new Error(response.error);
  }
  if (response.kind !== "export_font") {
    throw new Error("font worker returned the wrong response for export_font");
  }
  return new Uint8Array(response.fontBytes);
}
