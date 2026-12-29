#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -W)"
root="$(cd "$here/../.." && pwd -W)"
python="${MINER_PYTHON:-C:/Projects/Tickora/.venv/Scripts/python.exe}"
folder="${1:-$root/work/miner/made}"
"$python" -I "$root/tools/canonical_glb/canonical_glb.py" "$folder"/miner_*.glb
"$python" "$root/tools/creatures/check.py" --budget 20000 "$folder"/miner_*.glb
"$python" -I "$root/tools/check_mesh/check_mesh.py" "$folder"/miner_*.glb | "$python" -I "$root/tools/mesh_gate/mesh_gate.py" || echo "the mesh gate for kit pieces does not pass: see docs/design/miner.md"
