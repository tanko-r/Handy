Handy for Windows x64

Choose your ZIP
  With-Models includes Cohere speech recognition and Qwen Muesli cleanup.
  No-Models is the smaller upgrade. It includes the built-in voice detector
  but needs a speech model before you can dictate.

Extract the entire ZIP into a NEW writable folder. Do not extract it over
an older installation. Keep Handy_Source beside START-HANDY.cmd.

First launch
  Double-click START-HANDY.cmd and choose one option.
  U   Upgrade from a previous portable installation.
  M   Copy just the models. Keep the new settings and empty history.
  S   Start with the files already here. Choose this for a fresh install
      with models or after a manual copy.
  Q   Quit without starting Handy.

Upgrade and keep your history
  1. Quit the old Handy from the system tray. Keep the old folder as a backup.
  2. In the new folder run START-HANDY.cmd and press U.
  3. In File Explorer open your old download, Handy_Source or Data folder.
     Click the address bar, copy its full path, paste it into the prompt
     and press Enter. An older folder containing handy.exe and Data works too.
  4. Wait for the copy to finish. Verify your shortcuts, history and audio
     playback before deleting the old copy. Settings can include API keys
     and remote provider choices. Keep both Data folders private.

U copies settings, the history database, saved WAV recordings and missing
GGUF models. It keeps existing models with the same name. Use a fresh
extraction if you already started Handy or need to retry a partial upgrade.
Allow enough disk space for the files being copied.

Add or reuse models
  Choose M and paste the old folder path as above. You can also quit Handy
  and drag a Data, models or text-models folder onto START-HANDY.cmd at
  any time. This copies missing GGUF files only. It leaves settings and
  history alone. To replace a same-named model, back up the old file and
  copy its replacement manually while Handy is closed.

  With no previous installation, use With-Models or get individual files at
  https://github.com/tanko-r/Handy/releases/tag/v7-muesli-cleanup-2026.12.15
  Drag one downloaded GGUF at a time onto START-HANDY.cmd. It recognizes
  the three v7 release filenames and renames them automatically. For other
  files choose S for speech or T for text cleanup. For manual copies use
  the following names under Handy_Source\Data.

  Required speech model
    Handy-v7-Cohere-Transcribe-2-Nano-Q8_0.gguf
    -> models\cohere-transcribe-2.0-nano-Q8_0.gguf
  Default local cleanup model (optional for speech alone)
    Handy-v7-Qwen-Muesli-0.8B-Q8_0.gguf
    -> text-models\qwen35-0.8b-muesli-v15-Q8_0.gguf

Manual upgrade if PowerShell is unavailable
  Quit both copies. Before starting the new copy, open Handy_Source\Data.
  Copy settings_store.json from the old Data folder over the fresh default.
  Copy history.db and any history.db-wal, history.db-shm or history.db-journal
  beside it. Copy the recordings folder. Merge models and text-models,
  skipping duplicates. Keep the new app files. Run START-HANDY.cmd and
  choose S. Models stored in a separate download cache may need to be
  downloaded again in Handy.

Dictate
  Allow microphone access. Click in a text field, hold Ctrl+Space, speak,
  then release to paste. Use Ctrl+Shift+Space for configured text cleanup.
  Both bundled models run locally. Remote cleanup sends text to the provider
  you select. The first dictation may take longer while the models load.
