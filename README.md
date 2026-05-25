# DarkGEN

Match dark and bias calibration frames to light frames for astrophotography toolchains.

Uses FITS metadata to match the camera, exposure, ISO, and CCD temperature with a given set of light frames. Stores dark and bias frames in a flat hierarchy locally, `~/.darkgen/`.

# Usage

Upload dark and bias data. Automatically rejects duplicate files and handles name collisions.

Copies valid FITS files into `~/.darkgen/`. Before data is written into `~/.darkgen/`, the directory is copied into `~/.darkgen.bak.tar`. If `~/.darkgen/` is ever corrupted or deleted, reload the data in `~/.darkgen.bak.tar`. Pass `-nb` for `no backup`.

```console
$ darkgen -v -u path-to-darks
$ darkgen -v -u path-to-biases
```

Report the data stored in `~/.darkgen/`, organized into a table for each camera.

```console
$ darkgen -r
Canon DSLR EOS R5
                     13c     14c     15c     19c     20c     21c
  0.001s    800i       -       -       -      10     125      15
    180s    800i      19      44       8       -       -       -
```

Collect matching dark and bias frames into a folder in the current working directory. Prompts the user to expand the temperature range if the number of matches is insufficient:

```console
$ darkgen -v raw/rho-ophiuchi/Light/
[INFO] LIGHT: Camera="Canon DSLR EOS R5" 180exp 800iso 17c..23c
Canon DSLR EOS R5
                     13c     14c     15c     19c     20c     21c
  0.001s    800i       -       -       -      10     125      15
    180s    800i      19      44       8       -       -       -
[INFO] DARK: Matched 0 in 17c..23c
Expand temperature range by 3c? [y/N]: y
[INFO] DARK: Matched 52 in 14c..26c
Expand temperature range by 3c? [y/N]:
[INFO] BIAS: Matched 150 in 17c..23c
Expand temperature range by 3c? [y/N]:
```
