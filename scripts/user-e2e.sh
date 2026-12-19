#!/usr/bin/env bash
cat <<'EOF'
SigmaType user-assisted local e2e checklist

Agent first:
- Run ./smoke. Fix smoke failures before asking the human to test.
- Give the human issue-specific steps in addition to this baseline.
- Record PASS, FAIL, or pending in the relevant issue.

Human:
1. Run ./dev in the Codespaces terminal.
2. Forward port 5173 in the Ports tab and open the forwarded URL.
3. Confirm the SigmaType header and editor shell are visible.
4. Confirm WASM status leaves Loading WASM and shows ready state or version.
5. Confirm family, style, and units per em populate instead of staying Loading.
6. Click each glyph button and note selection or canvas changes.
7. Confirm the canvas is visible, not blank in an unexpected way, and layout does not overlap.
8. Complete the issue-specific interaction steps from the agent.
9. Note browser console errors if visible.
10. Suggest visual or workflow improvements.

Report back:
- Result: PASS or FAIL
- Browser and device:
- Steps completed:
- Screenshot if visual:
- Console errors:
- Suggestions:

Agent after report:
- Comment the result on the relevant issue.
- Open follow-up issues for failures or suggestions after duplicate search.
- Do not claim browser e2e passed from curl, Node, smoke, or automated e2e alone.
EOF
