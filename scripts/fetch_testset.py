"""Download a small LibriSpeech sample (73 utterances, ~8 min, one speaker) for `hark bench`.

Needs pyarrow + soundfile just for this script:  pip install pyarrow soundfile
Writes <out>/ls/*.wav, <out>/ls/refs.json, and <out>/monologue.wav (+ .txt): every utterance
joined with 0.8 s pauses and light noise, to drive `hark transcribe` / `hark --file` like a live talk.

    python scripts/fetch_testset.py testdata
    hark bench testdata/ls/refs.json
"""

import io
import json
import sys
import urllib.request
from pathlib import Path

import numpy as np
import pyarrow.parquet as pq
import soundfile as sf

URL = ("https://huggingface.co/datasets/hf-internal-testing/librispeech_asr_dummy/resolve/main/"
       "clean/validation-00000-of-00001.parquet")

out = Path(sys.argv[1] if len(sys.argv) > 1 else "testdata")
(out / "ls").mkdir(parents=True, exist_ok=True)
rows = pq.read_table(io.BytesIO(urllib.request.urlopen(URL).read())).to_pylist()
refs, parts, text = [], [], []
for r in rows:
    audio, rate = sf.read(io.BytesIO(r["audio"]["bytes"]), dtype="float32")
    path = out / "ls" / f"{r['id']}.wav"
    sf.write(path, audio, rate, subtype="PCM_16")
    refs.append({"path": path.name, "text": r["text"]})
    parts += [audio, np.zeros(int(0.8 * rate), np.float32)]
    text.append(r["text"])
(out / "ls" / "refs.json").write_text(json.dumps(refs, indent=0))
mono = np.concatenate(parts)
mono += np.random.default_rng(0).normal(0, 0.002, len(mono)).astype(np.float32)
sf.write(out / "monologue.wav", mono, 16000, subtype="PCM_16")
(out / "monologue.txt").write_text(" ".join(text))
print(f"{len(refs)} utterances, monologue {len(mono) / 16000:.0f}s -> {out}")
