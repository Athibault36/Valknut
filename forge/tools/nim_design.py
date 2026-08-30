#!/usr/bin/env python3
"""Call Nemotron-3.5 Lightning (NIM) for Valknut design. No secrets in output."""
from __future__ import annotations

import argparse
import json
import os
import sys
import urllib.error
import urllib.request
from datetime import datetime, timezone
from pathlib import Path


def load_dotenv(path: Path) -> None:
    if not path.is_file():
        sys.exit(f"Missing {path} — copy forge/.env.example and set NIM_API_KEY.")
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        key, val = line.split("=", 1)
        key = key.strip()
        val = val.strip().strip('"').strip("'")
        os.environ.setdefault(key, val)


def main() -> None:
    root = Path(__file__).resolve().parents[2]
    ap = argparse.ArgumentParser()
    ap.add_argument("--prompt", default="")
    ap.add_argument("--prompt-file", default="")
    ap.add_argument("--max-tokens", type=int, default=4096)
    args = ap.parse_args()

    load_dotenv(root / "forge" / ".env")
    api_key = os.environ.get("NIM_API_KEY", "")
    if not api_key:
        sys.exit("NIM_API_KEY empty in forge/.env")

    model = (
        os.environ.get("NIM_MODEL_DESIGN")
        or os.environ.get("NIM_MODEL_SUPPORT")
        or "nvidia/nemotron-3.5-lightning-30b-a3b"
    )
    base = (os.environ.get("NIM_BASE_URL") or "https://integrate.api.nvidia.com/v1").rstrip("/")

    prompt = args.prompt
    if args.prompt_file:
        prompt = (root / args.prompt_file).read_text(encoding="utf-8")
    if not prompt.strip():
        sys.exit("Provide --prompt or --prompt-file")

    system = (
        "You are the Valknut Forge design model (Nemotron-3.5 Lightning). "
        "Forge builds Valknut OS: custom Rust microkernel (Limine), not Linux. "
        "Mojo over C++ outside os/kernel; never Mojo in kernel. "
        "Prefer smallest next steps. Return: (1) design decisions, "
        "(2) ordered implementation steps, (3) serial/QEMU verification strings."
    )

    body = {
        "model": model,
        "temperature": 0.2,
        "top_p": 0.9,
        "max_tokens": args.max_tokens,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": prompt},
        ],
        # Keep answers short and actionable (avoid long hidden "thinking" dumps).
        "chat_template_kwargs": {"enable_thinking": False},
    }
    data = json.dumps(body).encode("utf-8")
    req = urllib.request.Request(
        f"{base}/chat/completions",
        data=data,
        headers={
            "Authorization": f"Bearer {api_key}",
            "Content-Type": "application/json",
            "Accept": "application/json",
        },
        method="POST",
    )
    print(f"==> NIM design model: {model}", file=sys.stderr)
    try:
        with urllib.request.urlopen(req, timeout=300) as resp:
            payload = json.loads(resp.read().decode("utf-8"))
    except urllib.error.HTTPError as e:
        err = e.read().decode("utf-8", errors="replace")
        sys.exit(f"NIM HTTP {e.code}: {err}")

    content = payload["choices"][0]["message"].get("content") or ""
    if not content.strip():
        sys.exit(f"Empty NIM response: {json.dumps(payload)[:500]}")

    out_dir = root / "forge" / "out"
    out_dir.mkdir(parents=True, exist_ok=True)
    out_file = out_dir / "nim-design-latest.md"
    stamp = datetime.now(timezone.utc).strftime("%Y-%m-%d %H:%M:%S UTC")
    out_file.write_text(
        f"# NIM design reply\n\n- Model: `{model}`\n- When: {stamp}\n\n---\n\n{content}\n",
        encoding="utf-8",
    )
    print(f"==> Wrote {out_file}", file=sys.stderr)
    try:
        print(content)
    except UnicodeEncodeError:
        sys.stdout.buffer.write(content.encode("utf-8", errors="replace"))
        sys.stdout.buffer.write(b"\n")


if __name__ == "__main__":
    main()
