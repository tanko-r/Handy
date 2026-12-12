# Portable local text models (custom v6)

Place compatible GGUF text models in `Data/text-models` beside `handy.exe`.
`Data/models` is for speech recognition. In Post-Processing choose **Local
Formatter (Offline)**, refresh models and select a filename. Only one text model
is loaded; switching unloads it before loading its replacement. Ordinary voice
capture does not invoke the text model. Failed formatting preserves raw text.

The default `qwen3-0.6b-cleanup-q8_0.gguf` and its selected prompt remain supported.
Other generic compatible text models use the selected prompt through the existing
Qwen-style nonthinking wrapper. A GGUF extension does not guarantee engine or
prompt compatibility.

## Exact Muesli profiles

Keep the following filename patterns so Handy can select the correct protocol:

- `qwen35-0.8b-muesli-v12-*.gguf` or `qwen35-0.8b-muesli-v15-*.gguf`
- `lfm3-1.7b-muesli-v15-*.gguf`

Names containing `muesli-cleanup-v15` also match. These profiles ignore the generic
prompt editor and use the publisher's exact instruction and raw transcript in a
single user turn, without a system message or extra security sentence. They use
greedy decoding, no repetition penalty, and a 1024-token cap. Qwen uses the
publisher's spaced nonthinking prefix; LFM3 includes its start-of-text token and
compact nonthinking prefix. No screen content/context is collected.

Empty, timed-out, truncated or over-expanded output falls back to raw text.
Existing number/negation guards remain enabled. They can conservatively reject
some valid rewrites; users should compare results on their own dictation.

Muesli model cards and revisions checked 2026-12-11:

- https://huggingface.co/Muesli-HQ/qwen35-0.8b-muesli-cleanup-v12-gguf
  revision `0e6b7446a64b170881bfe1af4b3ba892d18ecf3a`
- https://huggingface.co/Muesli-HQ/qwen35-0.8b-muesli-cleanup-v15-bf16
  revision `36dc503f0edc32f1a69811f275f8d4c7f31189ae`
- https://huggingface.co/Muesli-HQ/lfm3-1.7b-muesli-cleanup-v15-bf16
  revision `c7873e86b5ab2b836ec54d482226f06ce9c3cb78`

The v15 publisher releases are BF16 safetensors/MLX; this project's optional GGUF
Q8 files are local conversions from pinned BF16 revisions using the existing
vendored llama.cpp `aa16847d7c49c1094d076dc8e1cdd2413b485a98` converter and quantizer.
Qwen conversion uses `--no-mtp`. No downloaded Python model code is executed.

Qwen is Apache-2.0. LFM3 uses LFM Open License v1.0; see the unmodified license
included with its optional model pack and upstream card for usage terms.

## Update compatibility

v6 ships both `handy.exe` and `resources/formatter/handy_formatter.dll` (ABI2).
Replace both while Handy is closed; preserve all models/settings. The new EXE
also accepts the ABI1 DLL for the original formatter, but exact-prompt profiles
require the new DLL. ABI2 retains the old run export for native integrations.

## Reliability update (v7)

The original OpenVoice0.6B model can omit complete clauses, including amounts.
Validation intentionally rejects these rewrites. In the representative three-
question fixture, it dropped the $265 question. Qwen v15 and LFM3 v15 preserved
all three questions. Use one of these models for better cleanup reliability.

Local inference has a60-second budget (90 seconds for the full local pipeline,
including model loading/lock wait). Failed formatting retains raw text and
reports the specific local error in the existing notice panel. Native logs
record timing, character counts and whether text changed, without transcript
content. Selected-text capture waits for shortcut modifiers to be released.

Numeric checks remain enabled: a model that drops an amount or changes a
numeric citation is rejected. The update does not force acceptance of bad
rewrites. Smart apostrophes are normalized only for validation, so `don't` ->
`don’t` is not treated as a lost negation. No placeholder masking is used.

For site codes, add preferred spellings such as `DAN07`, `AVC43`, `EAT02` under
Advanced > Custom Words. Local formatting recognizes three-letter/two-digit
entries, including case-insensitive whitespace-split input such as `Dan 07`,
and applies the dictionary spelling before and after cleanup. It does not guess that every
three-letter word followed by digits is a site code (e.g. `May 07`). This works
for selected text as well as voice+format. Other custom words keep their
existing ASR behavior.
