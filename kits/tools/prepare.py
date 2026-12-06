"""Turn a recorded drum hit into a factory kit one-shot.

usage: prepare.py OUTPUT.wav SOURCE [SOURCE ...] --peak-db DB --max-seconds S
                  [--fade-ms MS] [--highpass-hz HZ] [--stereo]

Each SOURCE is decoded and resampled to 48 kHz by ffmpeg (soxr), after a
12 dB per octave high-pass at --highpass-hz when given, which removes room
rumble under an instrument that has no bass. Several sources are summed sample
for sample, which mixes the microphones of one hit.

The result is summed to mono unless --stereo is given. It starts at the zero
crossing before the first sample above -40 dB of the peak, at most 1 ms
earlier so that room noise before the stroke is not kept, and its first 0.1 ms
ramps up from exactly zero. It ends where it last exceeds -70 dB of the peak
or at --max-seconds, fades out over --fade-ms to exactly zero, is normalised
to --peak-db dBFS and is written as 32-bit float WAV.

Needs numpy and an ffmpeg built with libsoxr. The same inputs always give the
same bytes.
"""

import argparse
import pathlib
import struct
import subprocess

import numpy

SAMPLE_RATE = 48_000
ONSET_BELOW_PEAK_DB = -40.0
TAIL_BELOW_PEAK_DB = -70.0
LONGEST_LEAD_IN_FRAMES = SAMPLE_RATE // 1000
DECLICK_FRAMES = SAMPLE_RATE // 10_000


def gain(decibels: float) -> float:
    return 10.0 ** (decibels / 20.0)


def channel_count(source: pathlib.Path) -> int:
    probe = subprocess.run(
        [
            "ffprobe", "-v", "error", "-select_streams", "a:0",
            "-show_entries", "stream=channels", "-of", "csv=p=0", str(source),
        ],
        check=True,
        capture_output=True,
        text=True,
    )
    return int(probe.stdout.strip().rstrip(","))


def decode(source: pathlib.Path, highpass_hz: float | None) -> numpy.ndarray:
    channels = channel_count(source)
    filters = ["aformat=sample_fmts=dbl"]
    if highpass_hz is not None:
        filters.append(f"highpass=f={highpass_hz}:poles=2")
    filters.append(f"aresample={SAMPLE_RATE}:resampler=soxr:precision=28")
    decoded = subprocess.run(
        [
            "ffmpeg", "-v", "error", "-nostdin", "-i", str(source), "-map", "0:a:0",
            "-af", ",".join(filters),
            "-f", "f64le", "-acodec", "pcm_f64le", "-",
        ],
        check=True,
        capture_output=True,
    )
    return numpy.frombuffer(decoded.stdout, dtype="<f8").reshape(-1, channels)


def as_stereo(frames: numpy.ndarray) -> numpy.ndarray:
    if frames.shape[1] == 2:
        return frames
    return numpy.repeat(frames.mean(axis=1, keepdims=True), 2, axis=1)


def mix(sources: list[pathlib.Path], stereo: bool, highpass_hz: float | None) -> numpy.ndarray:
    decoded = [decode(source, highpass_hz) for source in sources]
    shaped = [as_stereo(frames) if stereo else frames.mean(axis=1, keepdims=True) for frames in decoded]
    mixed = numpy.zeros((max(len(frames) for frames in shaped), shaped[0].shape[1]))
    for frames in shaped:
        mixed[: len(frames)] += frames
    return mixed


def trim_start(frames: numpy.ndarray) -> numpy.ndarray:
    mono = frames.mean(axis=1)
    loudness = numpy.abs(frames).max(axis=1)
    onset = int(numpy.argmax(loudness > loudness.max() * gain(ONSET_BELOW_PEAK_DB)))
    start = onset
    while start > 0 and onset - start < LONGEST_LEAD_IN_FRAMES and mono[start - 1] * mono[onset] > 0.0:
        start -= 1
    trimmed = frames[start:].copy()
    crossed_zero = start == 0 or mono[start - 1] * mono[onset] <= 0.0
    fade_in = DECLICK_FRAMES if crossed_zero else onset - start
    trimmed[:fade_in] *= numpy.linspace(0.0, 1.0, fade_in, endpoint=False)[:, None]
    return trimmed


def trim_end(frames: numpy.ndarray, max_seconds: float, fade_ms: float) -> numpy.ndarray:
    loudness = numpy.abs(frames).max(axis=1)
    audible = numpy.nonzero(loudness > loudness.max() * gain(TAIL_BELOW_PEAK_DB))[0]
    fade = max(2, round(SAMPLE_RATE * fade_ms / 1000.0))
    length = min(int(audible[-1]) + 1 + fade, round(max_seconds * SAMPLE_RATE), len(frames))
    trimmed = frames[:length].copy()
    fade = min(fade, length)
    trimmed[length - fade :] *= numpy.linspace(1.0, 0.0, fade)[:, None]
    return trimmed


def normalise(frames: numpy.ndarray, peak_db: float) -> numpy.ndarray:
    return frames * (gain(peak_db) / numpy.abs(frames).max())


def write_float_wav(output: pathlib.Path, frames: numpy.ndarray) -> None:
    channels = frames.shape[1]
    data = frames.astype("<f4").tobytes()
    bytes_per_frame = 4 * channels
    format_chunk = struct.pack(
        "<4sIHHIIHHH", b"fmt ", 18, 3, channels, SAMPLE_RATE, SAMPLE_RATE * bytes_per_frame, bytes_per_frame, 32, 0
    )
    fact_chunk = struct.pack("<4sII", b"fact", 4, len(frames))
    data_chunk = struct.pack("<4sI", b"data", len(data)) + data
    body = b"WAVE" + format_chunk + fact_chunk + data_chunk
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_bytes(struct.pack("<4sI", b"RIFF", len(body)) + body)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("output", type=pathlib.Path)
    parser.add_argument("sources", type=pathlib.Path, nargs="+")
    parser.add_argument("--peak-db", type=float, required=True)
    parser.add_argument("--max-seconds", type=float, required=True)
    parser.add_argument("--fade-ms", type=float, default=10.0)
    parser.add_argument("--highpass-hz", type=float)
    parser.add_argument("--stereo", action="store_true")
    arguments = parser.parse_args()

    frames = mix(arguments.sources, arguments.stereo, arguments.highpass_hz)
    frames = trim_end(trim_start(frames), arguments.max_seconds, arguments.fade_ms)
    write_float_wav(arguments.output, normalise(frames, arguments.peak_db))


if __name__ == "__main__":
    main()
