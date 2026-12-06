import { inflateSync } from 'node:zlib';
import type { Locator } from '@playwright/test';

export interface Rgb {
  readonly r: number;
  readonly g: number;
  readonly b: number;
}

interface Image {
  readonly width: number;
  readonly height: number;
  readonly channels: number;
  readonly pixels: Uint8Array;
}

const SIGNATURE_BYTES = 8;
const CHANNELS_OF_COLOUR_TYPE: ReadonlyMap<number, number> = new Map([
  [2, 3],
  [6, 4],
]);

function paeth(left: number, up: number, upLeft: number): number {
  const guess = left + up - upLeft;
  const toLeft = Math.abs(guess - left);
  const toUp = Math.abs(guess - up);
  const toUpLeft = Math.abs(guess - upLeft);
  if (toLeft <= toUp && toLeft <= toUpLeft) return left;
  return toUp <= toUpLeft ? up : upLeft;
}

function decode(png: Buffer): Image {
  let at = SIGNATURE_BYTES;
  let width = 0;
  let height = 0;
  let channels = 0;
  const data: Buffer[] = [];
  while (at < png.length) {
    const length = png.readUInt32BE(at);
    const kind = png.toString('latin1', at + 4, at + 8);
    const body = png.subarray(at + 8, at + 8 + length);
    if (kind === 'IHDR') {
      width = body.readUInt32BE(0);
      height = body.readUInt32BE(4);
      const found = CHANNELS_OF_COLOUR_TYPE.get(body.readUInt8(9));
      if (body.readUInt8(8) !== 8 || found === undefined || body.readUInt8(12) !== 0) {
        throw new Error('the screenshot is not an 8-bit RGB or RGBA image without interlace');
      }
      channels = found;
    }
    if (kind === 'IDAT') data.push(body);
    at += 12 + length;
  }
  const raw = inflateSync(Buffer.concat(data));
  const stride = width * channels;
  const pixels = new Uint8Array(height * stride);
  for (let row = 0; row < height; row += 1) {
    const filter = raw.readUInt8(row * (stride + 1));
    for (let index = 0; index < stride; index += 1) {
      const value = raw.readUInt8(row * (stride + 1) + 1 + index);
      const left = index >= channels ? (pixels[row * stride + index - channels] ?? 0) : 0;
      const up = row > 0 ? (pixels[(row - 1) * stride + index] ?? 0) : 0;
      const upLeft =
        row > 0 && index >= channels ? (pixels[(row - 1) * stride + index - channels] ?? 0) : 0;
      const predicted = [0, left, up, Math.floor((left + up) / 2), paeth(left, up, upLeft)][filter];
      if (predicted === undefined) throw new Error(`unknown PNG filter ${filter}`);
      pixels[row * stride + index] = (value + predicted) & 0xff;
    }
  }
  return { width, height, channels, pixels };
}

export async function colourAt(locator: Locator, share: { x: number; y: number }): Promise<Rgb> {
  const image = decode(await locator.screenshot({ animations: 'disabled' }));
  const x = Math.min(image.width - 1, Math.floor(image.width * share.x));
  const y = Math.min(image.height - 1, Math.floor(image.height * share.y));
  const at = (y * image.width + x) * image.channels;
  return { r: image.pixels[at] ?? 0, g: image.pixels[at + 1] ?? 0, b: image.pixels[at + 2] ?? 0 };
}

function channelLuminance(value: number): number {
  const share = value / 255;
  return share <= 0.040_45 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4;
}

function luminance(colour: Rgb): number {
  return (
    0.2126 * channelLuminance(colour.r) +
    0.7152 * channelLuminance(colour.g) +
    0.0722 * channelLuminance(colour.b)
  );
}

export function contrast(a: Rgb, b: Rgb): number {
  const [light, dark] = [luminance(a), luminance(b)].toSorted((x, y) => y - x);
  return ((light ?? 0) + 0.05) / ((dark ?? 0) + 0.05);
}
