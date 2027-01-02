# 0382: A mod with files is read from its folder, and one ships

Date: 2026-12-30. Status: accepted. Builds on 0280 and open-world 0580.

## Decision

- `--mod` and `--check-mod` read the mod file and the files it names from the
  same folder. The names cannot be paths, so nothing else is read.
- **`earth-client --check-mod`** opens the files as players' clients will and
  says what is in them and what is wrong. `earth-server` has it too, without
  the sounds, for it has nothing to open them with.
- **`mods/street-organ` ships**, in pages too: a model, a picture, a tune and a
  bell. `make.py` beside it makes them from arithmetic, so that nobody else
  has a claim to them and anybody can see how a file is put together.

## Consequences

- The four files add 0.4 MB to every build.
- A page still reads no mod of a stranger by itself. It gets one, with its
  files, from the server it joins.
