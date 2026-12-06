# Fixtures

`loop30.mp3` is this project's own audio: the three drum loops of
`crates/lp-analysis/tests/loops` (rendered from the drum presets, see the
`loops.toml` beside them) played one after another and repeated for thirty
seconds, then encoded with ffmpeg:

```
ffmpeg -i kick_hat_snare.wav -i kick_clap_rim.wav -i ghost_notes.wav \
  -filter_complex "[0:a][1:a][2:a]concat=n=3:v=0:a=1,aloop=loop=-1:size=2000000[a]" \
  -map "[a]" -t 30 -map_metadata -1 -ar 44100 -ac 2 -c:a libmp3lame -b:a 128k loop30.mp3
```
