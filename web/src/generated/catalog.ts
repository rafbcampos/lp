// Generated from the Rust core by `lp-cli generate`. Do not edit.

import type { ModuleView } from './protocol.ts';

export const catalogModules: readonly ModuleView[] = [
  {
    "id": "lp.va",
    "name": "Subtractive",
    "kind": "source",
    "teaches": "subtractive synthesis",
    "help": {
      "what": "A classic synth: bright waveforms from one or two oscillators, a filter that carves away the top, and an envelope that shapes the loudness.",
      "listen": "Start bright and buzzy, then close the filter and hear the sound turn round and dark. Detune the oscillators or add copies and it thickens into a wide, moving wall.",
      "when": "Basses, leads, pads and stabs. The all-rounder to reach for first, and the best place to learn what each knob of a synth does."
    },
    "one_shot": false,
    "sidechain": false,
    "cost": "heavy",
    "pages": [
      {
        "name": "Oscillators",
        "owner": "module",
        "params": [
          1,
          3,
          14,
          15
        ],
        "part": 0,
        "parts": 1
      },
      {
        "name": "Mixer",
        "owner": "module",
        "params": [
          7,
          8,
          9
        ],
        "part": 0,
        "parts": 1
      },
      {
        "name": "Width",
        "owner": "module",
        "params": [
          10,
          11,
          12,
          13
        ],
        "part": 0,
        "parts": 1
      },
      {
        "name": "Filter",
        "owner": "shell",
        "params": [
          0,
          1,
          2
        ],
        "part": 0,
        "parts": 2
      },
      {
        "name": "Filter",
        "owner": "shell",
        "params": [
          3,
          12
        ],
        "part": 1,
        "parts": 2
      },
      {
        "name": "Envelope",
        "owner": "shell",
        "params": [
          4,
          5,
          6,
          7
        ],
        "part": 0,
        "parts": 1
      },
      {
        "name": "Voice",
        "owner": "shell",
        "params": [
          8,
          9,
          10,
          11
        ],
        "part": 0,
        "parts": 1
      }
    ],
    "params": [
      {
        "param": 0,
        "name": "Shape",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.33333334,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "Morphs the first oscillator from a soft triangle through a buzzy saw to a hollow square, then narrows the square into a thin pulse.",
          "listen": "The triangle is round like a flute, the saw bright and even, the square hollow like a clarinet, and the narrow pulse reedy and nasal.",
          "when": "Saw for basses, strings and big leads. Square for hollow leads and organ tones. Triangle for soft, gentle parts. Move it slowly with an LFO near the top for a classic shimmering pulse pad."
        }
      },
      {
        "param": 1,
        "name": "Second shape",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.5,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "waveform",
        "help": {
          "what": "Morphs the second oscillator from a triangle to a saw, then cuts a widening notch into the saw.",
          "listen": "The triangle is soft, the saw bright, and the notched saw turns hollow and slightly metallic.",
          "when": "Pair a different second shape with the first to get a richer tone than two of the same. In supersaw mode it does nothing."
        }
      },
      {
        "param": 3,
        "name": "Second pitch",
        "unit": "semitones",
        "min": -24.0,
        "max": 24.0,
        "curve": "linear",
        "default": 0.5,
        "steps": 49,
        "labels": [],
        "main": false,
        "visual": "waveform",
        "help": {
          "what": "Moves the second oscillator up or down in semitones against the first.",
          "listen": "An octave adds weight or sparkle; a fifth, 7 semitones, gives a fixed power chord.",
          "when": "Minus 12 to thicken a bass, plus 12 to brighten keys, plus 7 for a rave stab. In supersaw mode it does nothing."
        }
      },
      {
        "param": 4,
        "name": "Detune",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.25,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "modulation",
        "help": {
          "what": "Pulls the oscillators apart in pitch. With two oscillators it is a small offset between them; in the supersaw it spreads all seven saws.",
          "listen": "A slow beating at small amounts, a thick chorus in the middle, and a wide swarm at the top.",
          "when": "A little on almost everything. Keep it near zero on sub basses so the low end stays steady. Turn the supersaw's detune up for trance leads."
        }
      },
      {
        "param": 5,
        "name": "Mix",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.5,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "level",
        "help": {
          "what": "Balances the two oscillators. In the supersaw it balances the middle saw against the six around it.",
          "listen": "With two oscillators you hear which shape and pitch leads. In the supersaw, low is one clean saw and high is the full, wide swarm.",
          "when": "Halfway for a full two-oscillator sound, one end when you want a single clean oscillator. Around three quarters for a classic supersaw."
        }
      },
      {
        "param": 6,
        "name": "Sub",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.0,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "level",
        "help": {
          "what": "Adds a low tone one or two octaves under the note.",
          "listen": "The note feels heavier without getting brighter.",
          "when": "On basses, and on thin leads that need a floor. Take it off chords that already sit low."
        }
      },
      {
        "param": 7,
        "name": "Sub tone",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.0,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "waveform",
        "help": {
          "what": "Morphs the sub from a pure sine to a square.",
          "listen": "A sine is felt more than heard; a square growls and survives small speakers.",
          "when": "Sine under a busy bass, square when the bass disappears on a phone."
        }
      },
      {
        "param": 8,
        "name": "Sub depth",
        "unit": "none",
        "min": 0.0,
        "max": 1.0,
        "curve": "linear",
        "default": 0.0,
        "steps": 2,
        "labels": [
          "One octave down",
          "Two octaves down"
        ],
        "main": false,
        "visual": "level",
        "help": {
          "what": "Puts the sub one or two octaves below the note.",
          "listen": "Two octaves down is weight rather than pitch.",
          "when": "One octave for most basses. Two for leads played high up."
        }
      },
      {
        "param": 9,
        "name": "Noise",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.0,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "level",
        "help": {
          "what": "Adds white noise to the mix.",
          "listen": "Breath and air at low amounts, wind at high ones.",
          "when": "A trace makes pads and plucks less sterile. More, with the filter sweeping, for risers and wind."
        }
      },
      {
        "param": 10,
        "name": "Copies",
        "unit": "none",
        "min": 1.0,
        "max": 5.0,
        "curve": "linear",
        "default": 0.0,
        "steps": 5,
        "labels": [
          "One",
          "Two",
          "Three",
          "Four",
          "Five"
        ],
        "main": false,
        "visual": "modulation",
        "help": {
          "what": "Plays several copies of both oscillators at once, each starting at its own point in the wave.",
          "listen": "One copy is focused. Each extra copy makes a wider, denser crowd.",
          "when": "Three to five for pads and big leads. One for basses that must stay tight. The supersaw already has its own seven saws, so it ignores this."
        }
      },
      {
        "param": 11,
        "name": "Thickness",
        "unit": "semitones",
        "min": 0.0,
        "max": 0.5,
        "curve": "linear",
        "default": 0.3,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "modulation",
        "help": {
          "what": "How far the copies are detuned from each other. Needs at least two copies.",
          "listen": "From a gentle shimmer to a swarm.",
          "when": "Raise it until the chord glows, then back off before it sounds out of tune."
        }
      },
      {
        "param": 12,
        "name": "Width",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.4,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "modulation",
        "help": {
          "what": "Places the oscillators, their copies and the supersaw's saws across the stereo field.",
          "listen": "The sound moves from a point in the middle to both edges of the room.",
          "when": "Wide for pads, stabs and leads. Near zero for basses, which belong in the middle."
        }
      },
      {
        "param": 13,
        "name": "Drift",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.15,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "modulation",
        "help": {
          "what": "Lets the pitch wander slowly, differently for every note, and lets the second oscillator wander on its own a little.",
          "listen": "Notes stop sounding identical, like hardware that has not quite warmed up.",
          "when": "A little for warmth. A lot for worn tape and seasick pads."
        }
      },
      {
        "param": 14,
        "name": "Sync",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.0,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "waveform",
        "help": {
          "what": "Locks the first oscillator to restart in time with the note while it runs faster inside, which adds a tearing, vocal edge.",
          "listen": "As you turn it up the tone sweeps through screaming, talking overtones, while the note's pitch stays the same.",
          "when": "The classic sync lead: turn it up and sweep it with an envelope or an LFO. Leave it at zero for ordinary tones. In supersaw mode it does nothing."
        }
      },
      {
        "param": 15,
        "name": "Oscillators",
        "unit": "none",
        "min": 0.0,
        "max": 1.0,
        "curve": "linear",
        "default": 0.0,
        "steps": 2,
        "labels": [
          "Two oscillators",
          "Supersaw"
        ],
        "main": false,
        "visual": "waveform",
        "help": {
          "what": "Chooses what makes the raw sound: two oscillators you can shape and tune against each other, or a supersaw of seven saws.",
          "listen": "Two oscillators sound focused and can beat slowly against each other. The supersaw is a shimmering wall of sound.",
          "when": "Two oscillators for basses, leads, keys and most things. The supersaw for huge trance leads, anthem chords and bright pads."
        }
      }
    ]
  },
  {
    "id": "lp.drum",
    "name": "Drum",
    "kind": "source",
    "teaches": "drum synthesis",
    "help": {
      "what": "Drum sounds built by synthesis: kicks, snares, hats, claps and percussion, each from its own small model.",
      "listen": "Tune moves the pitch of the hit, Decay how long it rings, Tone and Snap how bright and sharp it starts. Small turns change the whole feel of a kit.",
      "when": "Electronic kits of any style. Shape each row of the kit editor, and keep the kick short when the bass is busy."
    },
    "one_shot": true,
    "sidechain": false,
    "cost": "heavy",
    "pages": [
      {
        "name": "Hit",
        "owner": "module",
        "params": [
          0,
          5,
          6,
          7
        ],
        "part": 0,
        "parts": 1
      },
      {
        "name": "Filter",
        "owner": "shell",
        "params": [
          0,
          1,
          2
        ],
        "part": 0,
        "parts": 2
      },
      {
        "name": "Filter",
        "owner": "shell",
        "params": [
          3,
          12
        ],
        "part": 1,
        "parts": 2
      },
      {
        "name": "Voice",
        "owner": "shell",
        "params": [
          8,
          9,
          10,
          11
        ],
        "part": 0,
        "parts": 1
      }
    ],
    "params": [
      {
        "param": 0,
        "name": "Model",
        "unit": "none",
        "min": 0.0,
        "max": 7.0,
        "curve": "linear",
        "default": 0.0,
        "steps": 8,
        "labels": [
          "Analog kick",
          "Synth kick",
          "Analog snare",
          "Synth snare",
          "Closed hat",
          "Open hat",
          "Clap",
          "Percussion"
        ],
        "main": false,
        "visual": "waveform",
        "help": {
          "what": "Chooses what is being hit, and how it is built.",
          "listen": "Analog models ring like a struck circuit; synth models are tones and noise shaped by envelopes. Hats buzz, the clap is bursts of noise, percussion is a struck bar or bell.",
          "when": "Pick the role first, then the analog or synth flavour, then shape it with the four main knobs."
        }
      },
      {
        "param": 1,
        "name": "Tune",
        "unit": "semitones",
        "min": -36.0,
        "max": 36.0,
        "curve": "linear",
        "default": 0.5,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "Raises or lowers the pitch of the drum in semitones.",
          "listen": "Kicks become toms as they rise; hats and claps get smaller or larger; percussion moves like a tuned bell.",
          "when": "Tune the kick to the key of the bass, and move hats until they clear the snare."
        }
      },
      {
        "param": 2,
        "name": "Decay",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.5,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "envelope",
        "help": {
          "what": "How long the hit takes to die away.",
          "listen": "Short hits leave room; long ones fill the bar and blur into the next hit. A long analog kick turns into a booming bass note.",
          "when": "Shorten it when a groove sounds crowded. Lengthen kicks at slow tempos."
        }
      },
      {
        "param": 3,
        "name": "Tone",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.5,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "response",
        "help": {
          "what": "Brightness of the body.",
          "listen": "Kicks gain a beater, the analog snare more ringing overtones, the synth snare a metallic edge, hats more sizzle, the clap more bite, percussion turns from wood to metal.",
          "when": "Raise it when the drum gets lost in the mix, lower it when it pokes out."
        }
      },
      {
        "param": 4,
        "name": "Snap",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.5,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "envelope",
        "help": {
          "what": "How hard the attack hits.",
          "listen": "Kicks punch harder and, near the top, start to distort; snares trade drum for wires; hats and the clap sharpen; percussion is struck with a harder stick.",
          "when": "More for a groove that must cut through, less for one that sits behind the music."
        }
      },
      {
        "param": 5,
        "name": "Pitch drop",
        "unit": "semitones",
        "min": 0.0,
        "max": 24.0,
        "curve": "linear",
        "default": 0.0,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "envelope",
        "help": {
          "what": "Starts the hit higher and lets it fall to its tuned pitch.",
          "listen": "A small drop is punch, a large one is a laser.",
          "when": "A few semitones on kicks and toms; a full octave for electro."
        }
      },
      {
        "param": 6,
        "name": "Grit",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.0,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "waveform",
        "help": {
          "what": "Adds the rough part of the hit on top of its tone. Each model has its own.",
          "listen": "The analog kick growls as its own swing pushes its pitch up; the synth kick's wave turns dirty; snares get more wires that rattle on longer; hats turn from metal to hiss; the clap turns to raw noise; percussion lets you hear the stick strike.",
          "when": "To roughen a clean drum or push it forward in a busy mix. Keep it low on deep kicks that must stay round, and on hats that should ring like metal."
        }
      },
      {
        "param": 7,
        "name": "Drive",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.0,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "waveform",
        "help": {
          "what": "Pushes the hit into soft distortion.",
          "listen": "Louder and denser, with the attack rounded off and the tail pulled up.",
          "when": "On kicks that need to be heard on small speakers. Go easy on hats."
        }
      }
    ]
  },
  {
    "id": "lp.fm",
    "name": "FM",
    "kind": "source",
    "teaches": "frequency modulation",
    "help": {
      "what": "Two sine waves, one wobbling the pitch of the other so fast that new overtones appear: bells, glass and metal tones a filter cannot make.",
      "listen": "At low Amount it is a pure, soft tone. Turning Amount up adds overtones until it rings like a bell or growls; Ratio decides whether that sounds tuneful or clangy.",
      "when": "Electric pianos, bells, plucked basses and hard digital leads. Whole-number ratios sound tuneful, the others metallic and noisy."
    },
    "one_shot": false,
    "sidechain": false,
    "cost": "heavy",
    "pages": [
      {
        "name": "Character",
        "owner": "module",
        "params": [
          4,
          5
        ],
        "part": 0,
        "parts": 1
      },
      {
        "name": "Width",
        "owner": "module",
        "params": [
          6
        ],
        "part": 0,
        "parts": 1
      },
      {
        "name": "Filter",
        "owner": "shell",
        "params": [
          0,
          1,
          2
        ],
        "part": 0,
        "parts": 2
      },
      {
        "name": "Filter",
        "owner": "shell",
        "params": [
          3,
          12
        ],
        "part": 1,
        "parts": 2
      },
      {
        "name": "Envelope",
        "owner": "shell",
        "params": [
          4,
          5,
          6,
          7
        ],
        "part": 0,
        "parts": 1
      },
      {
        "name": "Voice",
        "owner": "shell",
        "params": [
          8,
          9,
          10,
          11
        ],
        "part": 0,
        "parts": 1
      }
    ],
    "params": [
      {
        "param": 0,
        "name": "Ratio",
        "unit": "none",
        "min": 0.0,
        "max": 22.0,
        "curve": "linear",
        "default": 0.18181819,
        "steps": 23,
        "labels": [
          "0.5",
          "0.5 beating",
          "0.71",
          "0.79",
          "1",
          "1 beating",
          "1.41",
          "1.57",
          "1.75",
          "2",
          "2 beating",
          "2.25",
          "2.75",
          "2.83",
          "3",
          "3.14",
          "3.46",
          "4",
          "4.24",
          "4.71",
          "5",
          "5.66",
          "8"
        ],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "How fast the hidden second wave runs compared with the note you hear. The wave you hear is pushed back and forth by this hidden one.",
          "listen": "Whole numbers like 1, 2 and 3 keep the tone musical, like a reed or an organ. In-between ratios like 1.41 or 3.14 ring like metal: bells, gongs, clangs.",
          "when": "1 or 2 for basses, keys and leads. 3 or 4 for glassy, bright keys. 1.41, 2.75 or 3.46 for bells and metal. The 'beating' ratios add a slow shimmer."
        }
      },
      {
        "param": 1,
        "name": "Amount",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.4,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "How hard the hidden wave pushes the one you hear. This is the main brightness control of FM.",
          "listen": "At zero you hear a pure, round sine. Turning up adds more and more overtones, from soft and woody to bright, brassy and buzzing.",
          "when": "Low for flutes and soft pads, the middle for electric pianos and basses, high for brass and growls. Move it with an envelope so each note starts bright and mellows."
        }
      },
      {
        "param": 2,
        "name": "Feedback",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.0,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "Feeds some of the sound back into the hidden wave, roughening its shape.",
          "listen": "Clean at zero. Turning up adds grit and edge, and at the top a hiss of noise on bright settings.",
          "when": "A little on basses and leads that need bite. Leave it at zero for bells, pianos and pads."
        }
      },
      {
        "param": 3,
        "name": "Sub",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.0,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "Adds a second tone an octave below the note, which the hidden wave also pushes.",
          "listen": "The note gets a heavier floor. With more Amount the low tone growls too.",
          "when": "On basses and on thin leads. Keep it low on bells, where it muddies the ring."
        }
      },
      {
        "param": 4,
        "name": "Chaos",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.0,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "modulation",
        "help": {
          "what": "Lets the sound you hear nudge the speed of the hidden wave, so the two stop lining up.",
          "listen": "Nothing at zero. As you turn it up with some Amount, the tone wobbles, then breaks into an unstable, crunchy rasp.",
          "when": "For noisy textures, sound effects and dirty drones. Most patches keep it at zero."
        }
      },
      {
        "param": 5,
        "name": "Touch",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.3,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "level",
        "help": {
          "what": "How much playing softer makes a note darker.",
          "listen": "Play a key softly and then hard: with Touch up, the hard note is much brighter, like a real electric piano.",
          "when": "Up on electric pianos, mallets and plucks you play by hand. Down on basses and pads that should stay even."
        }
      },
      {
        "param": 6,
        "name": "Width",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.0,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "modulation",
        "help": {
          "what": "Adds a slightly out-of-tune copy of the sound: added on the left, taken away on the right. The two speakers differ, while the sound in the middle stays the same.",
          "listen": "The sound spreads across the speakers and gently shimmers. At zero it sits in the middle.",
          "when": "On pads, keys and leads. Keep it at zero on basses so the low end stays solid."
        }
      }
    ]
  },
  {
    "id": "lp.wavetable",
    "name": "Wavetable",
    "kind": "source",
    "teaches": "wavetable synthesis",
    "help": {
      "what": "An oscillator that plays one of a row of stored waveforms and can glide through them, so the tone itself changes shape as you move.",
      "listen": "Sweep Position slowly and the sound morphs from hollow to bright to vocal with no filter at all. Steps snaps between the waves instead of gliding.",
      "when": "Evolving pads, modern basses and leads that move. Put a slow LFO on Position for a sound that never sits still."
    },
    "one_shot": false,
    "sidechain": false,
    "cost": "heavy",
    "pages": [
      {
        "name": "Finish",
        "owner": "module",
        "params": [
          4,
          5
        ],
        "part": 0,
        "parts": 1
      },
      {
        "name": "Filter",
        "owner": "shell",
        "params": [
          0,
          1,
          2
        ],
        "part": 0,
        "parts": 2
      },
      {
        "name": "Filter",
        "owner": "shell",
        "params": [
          3,
          12
        ],
        "part": 1,
        "parts": 2
      },
      {
        "name": "Envelope",
        "owner": "shell",
        "params": [
          4,
          5,
          6,
          7
        ],
        "part": 0,
        "parts": 1
      },
      {
        "name": "Voice",
        "owner": "shell",
        "params": [
          8,
          9,
          10,
          11
        ],
        "part": 0,
        "parts": 1
      }
    ],
    "params": [
      {
        "param": 0,
        "name": "Bank",
        "unit": "none",
        "min": 1.0,
        "max": 4.0,
        "curve": "linear",
        "default": 0.33333334,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "Which collection of waves you play, blending from one to the next between the numbers: 1 soft and pure, 2 rich and vocal, 3 old digital synth waves, 4 a shuffled mix.",
          "listen": "Bank 1 sounds clean and organ-like, 2 sings and buzzes, 3 sounds like an eighties digital keyboard, 4 jumps between surprises.",
          "when": "Start with 2 for leads and basses, 1 for organs and bells, 3 for pads and strings, 4 when you want something odd."
        }
      },
      {
        "param": 1,
        "name": "Position",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.3,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "Moves along a row of eight waves in the bank, blending smoothly from one to the next. Moving it while a note plays is the classic wavetable sweep.",
          "listen": "In most rows the sound brightens as you turn it up. Some waves sit on an overtone, so they sound higher than the note.",
          "when": "Set it for the tone you like, then let an envelope or a slow wave move it so the sound changes while it plays."
        }
      },
      {
        "param": 2,
        "name": "Row",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.0,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "Picks which of the eight rows of the bank Position moves along.",
          "listen": "A different row gives a different character, from smooth to hollow, vocal or metallic.",
          "when": "Try each row with Position in the middle until one fits, then shape it with Position."
        }
      },
      {
        "param": 3,
        "name": "Steps",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.0,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "How the waves join up. At zero they blend smoothly; turning up makes the sound jump from wave to wave instead.",
          "listen": "A sweep turns from a smooth glide into a staircase of distinct, slightly gritty tones.",
          "when": "Up for chiptune leads, glitchy basses and rhythmic sweeps. Down for pads and anything that should glide."
        }
      },
      {
        "param": 4,
        "name": "Lo-fi",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.0,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "level",
        "help": {
          "what": "Crushes the sound into a few coarse levels, like an old cheap sampler.",
          "listen": "A grainy, buzzing hiss rides on top of the note, strongest on quiet waves.",
          "when": "On leads and keys that should sound retro or broken. Leave it off for clean pads."
        }
      },
      {
        "param": 5,
        "name": "Width",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.0,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "modulation",
        "help": {
          "what": "Adds a slightly out-of-tune copy of the sound: added on the left, taken away on the right. The two speakers differ, while the sound in the middle stays the same.",
          "listen": "The sound spreads across the speakers and gently shimmers. At zero it sits in the middle.",
          "when": "On pads, strings and plucks. Keep it at zero on basses so the low end stays solid."
        }
      }
    ]
  },
  {
    "id": "lp.acid",
    "name": "Acid",
    "kind": "source",
    "teaches": "the acid bass line: one oscillator, one filter, accent and slide",
    "help": {
      "what": "One oscillator into a squelchy, resonant filter that sweeps on every note, with accents that bite harder and slides that glide between notes.",
      "listen": "Raise Resonance and Sweep and each note says wow. Accented steps snap brighter and louder; slid steps bend into the next pitch without a new attack.",
      "when": "Rubbery, hypnotic bass lines. Write a busy line of sixteenths with a few accents and slides, then ride Cutoff while it loops."
    },
    "one_shot": false,
    "sidechain": false,
    "cost": "heavy",
    "pages": [
      {
        "name": "Accent and wave",
        "owner": "module",
        "params": [
          4,
          5
        ],
        "part": 0,
        "parts": 1
      },
      {
        "name": "Slide",
        "owner": "module",
        "params": [
          6,
          7
        ],
        "part": 0,
        "parts": 1
      },
      {
        "name": "Filter",
        "owner": "shell",
        "params": [
          0,
          1,
          2
        ],
        "part": 0,
        "parts": 2
      },
      {
        "name": "Filter",
        "owner": "shell",
        "params": [
          3,
          12
        ],
        "part": 1,
        "parts": 2
      },
      {
        "name": "Voice",
        "owner": "shell",
        "params": [
          8,
          9,
          10,
          11
        ],
        "part": 0,
        "parts": 1
      }
    ],
    "params": [
      {
        "param": 0,
        "name": "Cutoff",
        "unit": "hertz",
        "min": 314.0,
        "max": 2394.0,
        "curve": "exponential",
        "default": 0.22902,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "response",
        "help": {
          "what": "Where the filter starts to close. Every note opens it from here and falls back here.",
          "listen": "Low: a dark, round bass. High: a bright, buzzy one. The squelch of each note starts from this point.",
          "when": "Set it first, then turn it slowly while the line plays: that slow turn is the sound of acid house."
        }
      },
      {
        "param": 1,
        "name": "Resonance",
        "unit": "percent",
        "min": 15.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.411765,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "response",
        "help": {
          "what": "How hard the filter rings at its edge.",
          "listen": "Low: smooth and round. High: a whistling, vowel-like squelch that follows every note, and the bass gets a little thinner.",
          "when": "Halfway or more for the classic squelch; keep it lower when the line has to carry the low end on its own."
        }
      },
      {
        "param": 2,
        "name": "Sweep",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.25,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "envelope",
        "help": {
          "what": "How far each note sweeps the filter open before it closes again.",
          "listen": "None: every note has the same colour. A lot: each note starts with a bright 'yow' that falls back down.",
          "when": "Raise it for lines that talk; lower it for a steady, solid bass under busy drums."
        }
      },
      {
        "param": 3,
        "name": "Decay",
        "unit": "seconds",
        "min": 0.2,
        "max": 2.0,
        "curve": "exponential",
        "default": 0.30103,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "envelope",
        "help": {
          "what": "How long the filter sweep of each ordinary note takes to close. Accented notes keep their own short sweep.",
          "listen": "Short: plucky, tight notes. Long: notes that stay open and growl.",
          "when": "Short for fast sixteenth lines, long for slow notes that should bloom."
        }
      },
      {
        "param": 4,
        "name": "Accent",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.5,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "envelope",
        "help": {
          "what": "How much harder accented notes hit. A note is accented when its velocity is above the ordinary 100.",
          "listen": "Accented notes jump out louder with a sharper 'wow' in the filter. Accents in a row push the filter higher each time.",
          "when": "Raise a few steps' velocity and turn this up to make the line bounce; at zero, accents do nothing."
        }
      },
      {
        "param": 5,
        "name": "Wave",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.85,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "waveform",
        "help": {
          "what": "Blends the oscillator from a saw to a square.",
          "listen": "Saw: bright, buzzy and full. Square: hollow, rubbery and a little quieter.",
          "when": "Saw for the classic screaming line, square for a rounder, woodier bass."
        }
      },
      {
        "param": 6,
        "name": "Slide time",
        "unit": "seconds",
        "min": 0.02,
        "max": 0.4,
        "curve": "exponential",
        "default": 0.3667,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "modulation",
        "help": {
          "what": "How long a slide takes to glide from one note to the next. A note slides when it starts before the previous one ends, with the voices set to Legato.",
          "listen": "Short: a quick scoop into the next note. Long: a slow, singing bend.",
          "when": "Leave it short for the classic slide; lengthen it for lazy, sliding leads."
        }
      },
      {
        "param": 7,
        "name": "Tuning",
        "unit": "hertz",
        "min": 400.0,
        "max": 480.0,
        "curve": "linear",
        "default": 0.5,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "waveform",
        "help": {
          "what": "The pitch the whole synth is tuned to, given as the frequency of the note A.",
          "listen": "Turning it bends every note slightly up or down; 440 Hz is standard.",
          "when": "Leave it at 440 unless you are playing along with a recording that is slightly off."
        }
      }
    ]
  },
  {
    "id": "lp.string",
    "name": "Physical",
    "kind": "source",
    "teaches": "physical modelling",
    "help": {
      "what": "A model of a real string or a struck bar of wood or metal: the sound comes from something vibrating, not from an oscillator.",
      "listen": "Each note starts with a pluck or a knock and rings away on its own. Material moves from a soft string to a bell; Bow keeps it singing while a key is held.",
      "when": "Plucks, harps, marimbas, bells and kalimbas: lifelike tones that ring and fade by themselves."
    },
    "one_shot": false,
    "sidechain": false,
    "cost": "heavy",
    "pages": [
      {
        "name": "Body",
        "owner": "module",
        "params": [
          0
        ],
        "part": 0,
        "parts": 1
      },
      {
        "name": "Strike",
        "owner": "module",
        "params": [
          5
        ],
        "part": 0,
        "parts": 1
      },
      {
        "name": "Filter",
        "owner": "shell",
        "params": [
          0,
          1,
          2
        ],
        "part": 0,
        "parts": 2
      },
      {
        "name": "Filter",
        "owner": "shell",
        "params": [
          3,
          12
        ],
        "part": 1,
        "parts": 2
      },
      {
        "name": "Voice",
        "owner": "shell",
        "params": [
          8,
          9,
          10,
          11
        ],
        "part": 0,
        "parts": 1
      }
    ],
    "params": [
      {
        "param": 0,
        "name": "Model",
        "unit": "none",
        "min": 0.0,
        "max": 1.0,
        "curve": "linear",
        "default": 0.0,
        "steps": 2,
        "labels": [
          "String",
          "Bar or bell"
        ],
        "main": false,
        "visual": "waveform",
        "help": {
          "what": "Chooses what is being played: a string, or a bar or bell.",
          "listen": "A string is plucked and rings like a guitar or harp. A bar or bell is struck and rings like a marimba, a vibraphone or a bell.",
          "when": "Pick the instrument family first, then shape it with the four main knobs."
        }
      },
      {
        "param": 1,
        "name": "Material",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.3,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "What the string or bar is made of, from soft to hard.",
          "listen": "A string goes from nylon to steel to stiff metal: its overtones drift out of tune with each other and it starts to clang. A bar goes from wood, through a string-like tone at about a third, to glass and bell metal, where the overtones spread far apart.",
          "when": "Low for warm plucks and marimbas, high for bells, metallic plucks and strange gongs."
        }
      },
      {
        "param": 2,
        "name": "Brightness",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.5,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "response",
        "help": {
          "what": "How hard and sharp the pluck or strike is.",
          "listen": "Low sounds like a thumb or a soft mallet: round and dark. High sounds like a pick or a hard mallet: bright and clicky.",
          "when": "Lower it for basses and gentle chords, raise it so a melody cuts through."
        }
      },
      {
        "param": 3,
        "name": "Decay",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.3,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "envelope",
        "help": {
          "what": "How long the string or bar keeps ringing after it is played.",
          "listen": "Short gives a muted, plucked thud; long rings on for many seconds, like a bell. Higher notes always die a little sooner, as on a real instrument.",
          "when": "Short for fast basslines and staccato parts, long for slow notes and bells."
        }
      },
      {
        "param": 4,
        "name": "Bow",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.0,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "modulation",
        "help": {
          "what": "Keeps feeding the string or bar while the note is held, as a bow or a breath would.",
          "listen": "At zero each note is plucked once and fades. Turning it up adds a scratchy, breathy sustain that holds until you let go. It is quiet when Brightness is low, because the bow then rubs gently.",
          "when": "For held, singing notes and drones. Move it with an envelope to strike a note and then bow it."
        }
      },
      {
        "param": 5,
        "name": "Position",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.0,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "waveform",
        "help": {
          "what": "Where the bar or bell is struck, from its end to its middle. It changes the bar or bell only, not the string.",
          "listen": "At the end every overtone rings. Towards the middle some overtones vanish and the tone gets hollower and purer.",
          "when": "Move it to find a softer or more hollow bell, or lock different positions on different steps."
        }
      }
    ]
  },
  {
    "id": "lp.pad",
    "name": "String machine",
    "kind": "source",
    "teaches": "the string machine",
    "help": {
      "what": "The old string machine: bright, buzzy tones stacked in octaves and thickened by a shimmering ensemble into one wide, lush chord.",
      "listen": "Hold a chord and hear it swirl and spread. Stops chooses which octaves sound; Ensemble adds the slow, rich chorus that makes it feel like a whole section.",
      "when": "Warm chord beds, retro strings and big sustained backgrounds. Play long chords and let them breathe under the rest."
    },
    "one_shot": false,
    "sidechain": false,
    "cost": "heavy",
    "pages": [
      {
        "name": "Filter",
        "owner": "shell",
        "params": [
          0,
          1,
          2
        ],
        "part": 0,
        "parts": 2
      },
      {
        "name": "Filter",
        "owner": "shell",
        "params": [
          3,
          12
        ],
        "part": 1,
        "parts": 2
      },
      {
        "name": "Envelope",
        "owner": "shell",
        "params": [
          4,
          5,
          6,
          7
        ],
        "part": 0,
        "parts": 1
      },
      {
        "name": "Voice",
        "owner": "shell",
        "params": [
          8,
          9,
          10,
          11
        ],
        "part": 0,
        "parts": 1
      }
    ],
    "params": [
      {
        "param": 0,
        "name": "Stops",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.2,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "Mixes the sawtooth and square tones of the string machine and their higher octaves, like pulling the stops of an organ.",
          "listen": "To the left a bright, buzzy sawtooth that sounds like bowed strings. Through the middle higher octaves join in and the sound gets thinner and shinier. To the right a hollow square tone, like an organ or a clarinet.",
          "when": "Left for strings, the middle for glassy, high strings, right for organs and reedy pads."
        }
      },
      {
        "param": 1,
        "name": "Brightness",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.7,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "response",
        "help": {
          "what": "Opens the filter each note passes through. The filter follows the note, so high and low notes keep the same colour.",
          "listen": "Low is muffled and soft, like strings in the next room. High lets every buzzing overtone through.",
          "when": "Lower it for a pad that sits behind everything, raise it for a pad that leads."
        }
      },
      {
        "param": 2,
        "name": "Ensemble",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.7,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "modulation",
        "help": {
          "what": "How much of the ensemble effect is mixed in: three slowly wavering copies of the sound that turn one keyboard into a section of players.",
          "listen": "At zero the sound is plain, still and in the middle. Turned up, it swims, thickens and spreads from left to right. This is what makes a string machine lush.",
          "when": "Most of the way up for classic string pads, down for a plain organ or a tight part."
        }
      },
      {
        "param": 3,
        "name": "Motion",
        "unit": "percent",
        "min": 35.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.5,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "modulation",
        "help": {
          "what": "How far the ensemble's copies waver in pitch.",
          "listen": "Low is a gentle shimmer. High is a deep, seasick swirl. You only hear it when Ensemble is up.",
          "when": "Keep it low for a clean, wide pad; raise it for a dreamy, old-tape kind of movement."
        }
      }
    ]
  },
  {
    "id": "lp.sampler",
    "name": "Sampler",
    "kind": "source",
    "teaches": "sampling",
    "help": {
      "what": "Plays a recording: by pitch from a root note, so every key transposes it, or cut into slices, one per key from C2 up.",
      "listen": "Pitch moves speed and pitch together, as a tape does. Start and End trim what each note plays; Reverse turns it round; Loop holds a short part for as long as a key is held.",
      "when": "Drum breaks to chop and replay, a voice or an instrument to play as notes, and one-shot hits for a kit."
    },
    "one_shot": false,
    "sidechain": false,
    "cost": "heavy",
    "pages": [
      {
        "name": "Loop",
        "owner": "module",
        "params": [
          4
        ],
        "part": 0,
        "parts": 1
      },
      {
        "name": "Filter",
        "owner": "shell",
        "params": [
          0,
          1,
          2
        ],
        "part": 0,
        "parts": 2
      },
      {
        "name": "Filter",
        "owner": "shell",
        "params": [
          3,
          12
        ],
        "part": 1,
        "parts": 2
      },
      {
        "name": "Envelope",
        "owner": "shell",
        "params": [
          4,
          5,
          6,
          7
        ],
        "part": 0,
        "parts": 1
      },
      {
        "name": "Voice",
        "owner": "shell",
        "params": [
          8,
          9,
          10,
          11
        ],
        "part": 0,
        "parts": 1
      }
    ],
    "params": [
      {
        "param": 0,
        "name": "Start",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.0,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "Where playback begins: in the whole recording, or in each slice.",
          "listen": "Moving it later skips the attack: a drum loses its click, a word loses its first letter.",
          "when": "Trim silence before a sound, or start inside it to find a different one. On a sliced loop every slice is trimmed by the same share of its own length."
        }
      },
      {
        "param": 1,
        "name": "End",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 1.0,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "Where playback stops: in the whole recording, or in each slice.",
          "listen": "Moving it earlier cuts the tail short, with a quick fade so it does not click.",
          "when": "Shorten a hit that rings too long, or keep only one part of a longer recording."
        }
      },
      {
        "param": 2,
        "name": "Pitch",
        "unit": "semitones",
        "min": -24.0,
        "max": 24.0,
        "curve": "linear",
        "default": 0.5,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "Plays the recording faster or slower, in semitones.",
          "listen": "Up is higher, shorter and thinner; down is lower, longer and heavier. Twelve semitones up is twice the speed.",
          "when": "Tune a sample to the song, or push a drum far from where it was recorded to change its character."
        }
      },
      {
        "param": 3,
        "name": "Direction",
        "unit": "none",
        "min": 0.0,
        "max": 1.0,
        "curve": "linear",
        "default": 0.0,
        "steps": 2,
        "labels": [
          "Forward",
          "Reverse"
        ],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "Plays the chosen part from its end to its start.",
          "listen": "Tails swell in and the attack arrives last, like a breath drawn in.",
          "when": "Before a downbeat, to lead the ear into it, or to turn a familiar sound into something new."
        }
      },
      {
        "param": 4,
        "name": "Loop",
        "unit": "none",
        "min": 0.0,
        "max": 1.0,
        "curve": "linear",
        "default": 0.0,
        "steps": 2,
        "labels": [
          "Off",
          "On"
        ],
        "main": false,
        "visual": "waveform",
        "help": {
          "what": "Repeats the part between start and end for as long as the note is held.",
          "listen": "A short loop becomes a steady tone; a long one becomes a rhythm. The join is blended so it does not tick.",
          "when": "To hold a short sample as long as a note needs. It works when the sample is played by pitch: a slice always plays once, to its end."
        }
      }
    ]
  },
  {
    "id": "lp.reverb",
    "name": "Reverb",
    "kind": "effect",
    "teaches": "space around a sound",
    "help": {
      "what": "The sound of a room: many soft echoes that blur into a tail behind every sound, from a small space to a big hall.",
      "listen": "Sounds move further away and gain a glowing tail. A longer decay lets notes hang and overlap; a bright tone adds sparkle, a dark one warmth.",
      "when": "On a send for most parts, to put them in one shared space. Keep drums and bass drier, give pads, keys and leads more."
    },
    "one_shot": false,
    "sidechain": false,
    "cost": "medium",
    "pages": [],
    "params": [
      {
        "param": 3,
        "name": "Size",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.5,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "envelope",
        "help": {
          "what": "How big the room is, from a small booth to a big concert hall.",
          "listen": "Small answers at once and sounds close; large takes a moment to bloom and every echo is further apart, so the sound seems to stand further back.",
          "when": "Small or medium for drums and quick parts, large for pads, slow chords and breakdowns. Set it before you play: turning it while the tail rings makes the room bend in pitch for a moment."
        }
      },
      {
        "param": 4,
        "name": "Decay",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.5,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "envelope",
        "help": {
          "what": "How long the reverb keeps ringing after the sound stops, from a quick room to a tail of many seconds.",
          "listen": "Low gives each hit a short glow of space; high lets one chord hang under the next and the next, until everything melts together.",
          "when": "Let the tail end before the next important hit, or the mix turns to mud. Go long on slow parts and in breakdowns."
        }
      },
      {
        "param": 9,
        "name": "Tone",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.55,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "response",
        "help": {
          "what": "How bright the room is. Low is a warm room of wood and curtains, high is a hard, shining room of glass and tile.",
          "listen": "Turning it down takes the hiss and fizz out of the tail and also thins the deepest boom; turning it up brings out the sparkle on cymbals and plucks.",
          "when": "Darker when the reverb hisses over the hats or crowds a vocal, brighter for airy leads and bells. Most parts sit well just above the middle."
        }
      },
      {
        "param": 0,
        "name": "Pre-delay",
        "unit": "seconds",
        "min": 0.0,
        "max": 0.25,
        "curve": "linear",
        "default": 0.08,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "envelope",
        "help": {
          "what": "A short wait between the sound and the start of its reverb, up to a quarter of a second.",
          "listen": "At zero the sound melts straight into the room; a little wait lets each hit stay crisp and clear in front, with the room opening up just behind it.",
          "when": "Around 20 to 40 milliseconds keeps snares, leads and vocals up front. Leave it at zero when the sound should seem far away."
        }
      }
    ]
  },
  {
    "id": "lp.delay",
    "name": "Delay",
    "kind": "effect",
    "teaches": "echo in time with the beat",
    "help": {
      "what": "Echoes in time with the beat, like an old tape machine: each repeat comes back darker and a little wobbly, and they fade instead of piling up.",
      "listen": "Notes answer themselves on the beat. More Repeats gives a longer trail, Ping-pong throws the echoes from side to side, Wobble makes the tape drift.",
      "when": "Leads, chords, vocals and single hits that need space and movement. Pick a Time that fits the groove, such as an eighth or a dotted eighth."
    },
    "one_shot": false,
    "sidechain": false,
    "cost": "medium",
    "pages": [
      {
        "name": "Stereo",
        "owner": "module",
        "params": [
          2
        ],
        "part": 0,
        "parts": 1
      }
    ],
    "params": [
      {
        "param": 0,
        "name": "Time",
        "unit": "none",
        "min": 0.0,
        "max": 10.0,
        "curve": "linear",
        "default": 0.7,
        "steps": 11,
        "labels": [
          "1/32",
          "1/16 triplet",
          "1/16",
          "1/8 triplet",
          "1/16 dotted",
          "1/8",
          "1/4 triplet",
          "1/8 dotted",
          "1/4",
          "1/4 dotted",
          "1/2"
        ],
        "main": true,
        "visual": "modulation",
        "help": {
          "what": "The gap between echoes, as a note length at the song's tempo, so the echoes always fall on the beat.",
          "listen": "Eighths double the groove, dotted eighths fall between the notes and roll, quarters answer the phrase. Changing it while echoes ring bends their pitch like a tape speeding up or slowing down.",
          "when": "Dotted eighth for melodies, sixteenths and triplets for tight rhythm, quarters and halves for dub throws."
        }
      },
      {
        "param": 1,
        "name": "Repeats",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.4,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "level",
        "help": {
          "what": "How many times each sound comes back. Every echo is fed onto the tape again to make the next one.",
          "listen": "From one echo to a cloud that rings for bars. Near the top the echoes pile up into a roar, but the tape rounds them off so they never get loud, and they always fade away in the end.",
          "when": "Low for rhythm, high when the echo is the part. Push it up for a moment on one note for a dub throw."
        }
      },
      {
        "param": 3,
        "name": "Tone",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.55,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "response",
        "help": {
          "what": "How fresh the tape is: high is new, bright tape, low is old, worn tape.",
          "listen": "Bright tape gives clear echoes that each lose a little sparkle; worn tape gives muffled, narrow echoes that get duller and thinner with every repeat until they sound far away.",
          "when": "Darker when the echoes compete with the part that made them, brighter when the echo should be heard clearly."
        }
      },
      {
        "param": 6,
        "name": "Wobble",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.2,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "modulation",
        "help": {
          "what": "How much the tape speed wavers, so the pitch of the echoes drifts in and out of tune.",
          "listen": "A little gives a gentle shimmer like a chorus; a lot makes the echoes sway and warble like a worn cassette. Louder playing makes it waver faster.",
          "when": "A touch on almost everything for tape character. None when the echoes must stay perfectly in tune, such as with piano or bells."
        }
      },
      {
        "param": 2,
        "name": "Ping-pong",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 1.0,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "level",
        "help": {
          "what": "Makes the echoes jump from one side to the other.",
          "listen": "Left, right, left. At zero each side keeps its own echoes and they stay where the sound is.",
          "when": "Up for wide leads and stabs. Down on sounds that should stay in one place."
        }
      }
    ]
  },
  {
    "id": "lp.chorus",
    "name": "Chorus",
    "kind": "effect",
    "teaches": "thickness and width from copies that drift in pitch",
    "help": {
      "what": "Copies of the sound that drift slightly in pitch and time beside the original, so one part sounds like several.",
      "listen": "The sound grows wider and gently shimmers. More Amount swirls more, Speed sets how fast it sways, Mode picks a flavour from subtle to lush.",
      "when": "Pads, keys, clean leads and bass, for width and warmth. A little on many parts works better than a lot on one."
    },
    "one_shot": false,
    "sidechain": false,
    "cost": "light",
    "pages": [],
    "params": [
      {
        "param": 7,
        "name": "Mode",
        "unit": "none",
        "min": 0.0,
        "max": 3.0,
        "curve": "linear",
        "default": 0.0,
        "steps": 4,
        "labels": [
          "I",
          "II",
          "I+II",
          "Ensemble"
        ],
        "main": true,
        "visual": "modulation",
        "help": {
          "what": "Which chorus you hear. I, II and I+II are the three settings of a famous early-eighties synth chorus; Ensemble is the thick, shimmering chorus of string machines.",
          "listen": "I is a slow, gentle sway. II moves faster and deeper. I+II runs both at once for a dense, wide sound. Ensemble adds three copies that wobble at two speeds, like a section of strings.",
          "when": "I on keys and chords you want warm but steady. II on pads and leads that should swim. I+II when one synth must fill both speakers. Ensemble on strings, organs and soft pads. A mono sound stays in the middle in Ensemble; the other three spread it wide."
        }
      },
      {
        "param": 1,
        "name": "Amount",
        "unit": "percent",
        "min": 25.0,
        "max": 150.0,
        "curve": "linear",
        "default": 0.6,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "modulation",
        "help": {
          "what": "How far the copies drift in pitch. At 100% each mode moves exactly as the original does; lower is subtler, higher is more seasick.",
          "listen": "Turn it down and the sound only gets a little wider and softer. Turn it up and the pitch audibly bends back and forth.",
          "when": "Around 100% for the classic sound. Lower on bass or on anything that must stay in tune with the rest. Higher for a deliberately wobbly, worn-out tape feel."
        }
      },
      {
        "param": 0,
        "name": "Speed",
        "unit": "percent",
        "min": 50.0,
        "max": 200.0,
        "curve": "exponential",
        "default": 0.5,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "modulation",
        "help": {
          "what": "How fast the copies drift, from half to twice the speed each mode normally runs at. Ensemble keeps its own two speeds and ignores this.",
          "listen": "Slower turns the motion into a slow breathing; faster turns it into a quick shimmer and then a vibrato.",
          "when": "Leave it at 100% for the authentic sound. Slow it down for long pads and drones, speed it up for a lively lead."
        }
      },
      {
        "param": 6,
        "name": "Tone",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.5,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "response",
        "help": {
          "what": "How bright the copies are. The original sounds dark because of the filters around its delay chips; this lets you open them up.",
          "listen": "Low keeps the chorus soft and behind the sound; high lets its shimmer and hiss come forward.",
          "when": "Low to middle for warm keys and pads. Higher on dull sounds that need sparkle, or when the chorus disappears in a busy mix."
        }
      }
    ]
  },
  {
    "id": "lp.drive",
    "name": "Drive",
    "kind": "effect",
    "teaches": "warmth from tape, tubes and a pushed mixing desk",
    "help": {
      "what": "Gentle saturation from a tape machine, a valve or a pushed mixing desk: it rounds the loudest peaks and adds warm overtones.",
      "listen": "As Drive rises the sound gets thicker and warmer and the sharpest peaks soften. Tone trims the fizz it adds.",
      "when": "Drums, bass, the whole mix, or anything that sounds thin and too clean. A little glues, a lot crunches."
    },
    "one_shot": false,
    "sidechain": false,
    "cost": "heavy",
    "pages": [],
    "params": [
      {
        "param": 5,
        "name": "Type",
        "unit": "none",
        "min": 0.0,
        "max": 2.0,
        "curve": "linear",
        "default": 0.0,
        "steps": 3,
        "labels": [
          "Tape",
          "Tube",
          "Console"
        ],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "What kind of warm saturation you get: tape, a tube stage, or a small mixing desk pushed hard.",
          "listen": "Tape rounds off peaks and softens the top, glueing a sound together. Tube adds a full, slightly lopsided warmth with an octave of body above the note. Console gets punchy and raw, with a spongy crunch when pushed.",
          "when": "Tape on the whole mix, drums and anything that sounds too clean and digital. Tube on bass, keys and voices that need body. Console on drums and electronic parts that should hit harder."
        }
      },
      {
        "param": 0,
        "name": "Drive",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.4,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "How hard the sound is pushed into the saturation. The level is matched for you, so the knob changes the colour, not the loudness.",
          "listen": "Low is almost clean, just a little thicker. As you turn it up, peaks get rounded, quiet details come forward and the sound gets denser and dirtier.",
          "when": "A little on almost everything that should feel analogue. More on drums and bass to make them feel louder at the same peak. Compare with the effect bypassed: it should sound fuller, not louder."
        }
      },
      {
        "param": 2,
        "name": "Tone",
        "unit": "hertz",
        "min": 800.0,
        "max": 18000.0,
        "curve": "exponential",
        "default": 1.0,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "response",
        "help": {
          "what": "Cuts the highs after the saturation.",
          "listen": "Turning it down smooths away any fizz the drive added, then makes the sound darker and further away.",
          "when": "Fully up for most uses. Lower it when a pushed sound gets harsh, or to tuck a part behind the others."
        }
      },
      {
        "param": 3,
        "name": "Output",
        "unit": "decibels",
        "min": -24.0,
        "max": 12.0,
        "curve": "linear",
        "default": 0.6666667,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "level",
        "help": {
          "what": "The loudness coming out of the effect.",
          "listen": "With the drive already level-matched, small changes here let you match the bypassed sound exactly.",
          "when": "Leave it at 0 dB unless the effect sounds louder or quieter than without it. Judge the drive only when both are equally loud."
        }
      }
    ]
  },
  {
    "id": "lp.distortion",
    "name": "Distortion",
    "kind": "effect",
    "teaches": "new harmonics from an overdriven, folded or reduced waveform",
    "help": {
      "what": "Rough distortion: an overdrive that clips, a folder that bends the wave back on itself, or a crusher that lowers the sample rate or the steps of loudness.",
      "listen": "More Amount means more grit and new overtones. Fold turns metallic and vocal, Rate adds a digital whine, Bits a grainy, stepped edge.",
      "when": "Bass growl, dirty drums and lo-fi textures. Use Tone to tame harsh highs and Output to keep the level in check."
    },
    "one_shot": false,
    "sidechain": false,
    "cost": "heavy",
    "pages": [],
    "params": [
      {
        "param": 0,
        "name": "Type",
        "unit": "none",
        "min": 0.0,
        "max": 3.0,
        "curve": "linear",
        "default": 0.0,
        "steps": 4,
        "labels": [
          "Overdrive",
          "Fold",
          "Rate",
          "Bits"
        ],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "How the sound is broken: an overdriven amplifier, a folder that bends loud peaks back, a lower sample rate, or fewer steps of loudness.",
          "listen": "Overdrive growls, then screams like a guitar amp. Fold turns a plain tone bright, metallic and vocal. Rate adds whistling tones that do not belong to the note. Bits makes it grainy and buzzy without touching its pitch.",
          "when": "Overdrive for leads, bass and drums that need aggression. Fold for basses and plucks that should come alive. Rate for lo-fi drums and textures. Bits for video-game leads and gritty drums."
        }
      },
      {
        "param": 1,
        "name": "Amount",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.4,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "How strongly the sound is broken. The level is matched for you, so the knob changes the character more than the loudness.",
          "listen": "Overdrive goes from warmth to a scream, Fold from a richer tone to metal or a voice, Rate from a faint shimmer to a muffled whistle, Bits from a fine grain to coarse, buzzing steps.",
          "when": "Start low and turn up until the part cuts through; much more than that and the note gets lost in the noise."
        }
      },
      {
        "param": 2,
        "name": "Tone",
        "unit": "hertz",
        "min": 400.0,
        "max": 18000.0,
        "curve": "exponential",
        "default": 0.8,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "response",
        "help": {
          "what": "Cuts the highs after the distortion, to tame fizz.",
          "listen": "Turning it down removes the hiss and sizzle first, then the bite, until only a dark growl is left.",
          "when": "Lower it until the distortion sits with the other parts instead of on top of them. Keep it higher for a sound that must cut."
        }
      },
      {
        "param": 3,
        "name": "Output",
        "unit": "decibels",
        "min": -24.0,
        "max": 12.0,
        "curve": "linear",
        "default": 0.6666667,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "level",
        "help": {
          "what": "The loudness coming out of the effect.",
          "listen": "With the amount already level-matched, small changes here match the bypassed sound or push the part forward.",
          "when": "Set it last, so the distorted part is as loud as it should be in the mix. For parallel use, keep it at 0 dB and blend with the wet control instead."
        }
      }
    ]
  },
  {
    "id": "lp.filter",
    "name": "Filter",
    "kind": "effect",
    "teaches": "carving sound with a resonant cutoff",
    "help": {
      "what": "A filter as an effect: it takes away the highs, the lows or everything but a band, with a resonant peak at the edge and a warm ladder type.",
      "listen": "Sweeping Cutoff opens and closes the sound like a wah. Resonance adds a singing whistle at the cutoff; Drive makes it thicker and dirtier.",
      "when": "Build-ups and breakdowns, thinning a part so others fit, or a slow sweep that makes a loop move."
    },
    "one_shot": false,
    "sidechain": false,
    "cost": "medium",
    "pages": [
      {
        "name": "Slope",
        "owner": "module",
        "params": [
          4
        ],
        "part": 0,
        "parts": 1
      }
    ],
    "params": [
      {
        "param": 0,
        "name": "Type",
        "unit": "none",
        "min": 0.0,
        "max": 4.0,
        "curve": "linear",
        "default": 0.0,
        "steps": 5,
        "labels": [
          "Low-pass",
          "High-pass",
          "Band-pass",
          "Notch",
          "Ladder low-pass"
        ],
        "main": true,
        "visual": "response",
        "help": {
          "what": "Which part of the sound is kept: lows, highs, a band, all but a band, or the lows through a warm ladder.",
          "listen": "Low-pass darkens, high-pass thins, band-pass focuses, notch hollows. The ladder cuts the highs hard and keeps a round, heavy bottom.",
          "when": "High-pass to clear the low end, low-pass to push a part back, the ladder when the sound should get warmer and fatter as it darkens."
        }
      },
      {
        "param": 1,
        "name": "Cutoff",
        "unit": "hertz",
        "min": 20.0,
        "max": 20000.0,
        "curve": "exponential",
        "default": 0.75,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "response",
        "help": {
          "what": "The frequency the filter works around.",
          "listen": "Sweep it slowly: the sound opens and closes.",
          "when": "Lock it on steps for rhythm, or turn it across a build."
        }
      },
      {
        "param": 2,
        "name": "Resonance",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.15,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "response",
        "help": {
          "what": "Lifts the frequencies right at the cutoff.",
          "listen": "From a plain edge to a whistle that follows the cutoff. The ladder rings and sings near the top but stops just short of whistling on its own.",
          "when": "Up for sweeps that sing. Down for plain tone shaping."
        }
      },
      {
        "param": 3,
        "name": "Drive",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.0,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "Pushes the sound into the filter harder, so it saturates like an overdriven circuit.",
          "listen": "A little warms and thickens; a lot growls, and the resonance turns gritty instead of shrill.",
          "when": "With high resonance, on basses and drum loops that should snarl, or to thicken a dark low-pass."
        }
      },
      {
        "param": 4,
        "name": "Slope",
        "unit": "none",
        "min": 0.0,
        "max": 1.0,
        "curve": "linear",
        "default": 1.0,
        "steps": 2,
        "labels": [
          "12 dB per octave",
          "24 dB per octave"
        ],
        "main": false,
        "visual": "response",
        "help": {
          "what": "How steeply the filter cuts. The ladder always cuts at twenty-four.",
          "listen": "Twelve leaves a softer edge, twenty-four closes hard.",
          "when": "Twelve for gentle tone, twenty-four for big sweeps."
        }
      }
    ]
  },
  {
    "id": "lp.compressor",
    "name": "Compressor",
    "kind": "effect",
    "teaches": "controlling loudness over time",
    "help": {
      "what": "Automatic volume control: it turns loud moments down so loud and quiet sit closer together, then lifts the whole part back up.",
      "listen": "Drums punch and hold together, held notes stay steady. A fast attack flattens the snap of a hit; a slow one lets it through before squeezing.",
      "when": "Drums, bass and the whole mix, for weight and glue. Let the kick drive its sidechain to make other parts duck under it."
    },
    "one_shot": false,
    "sidechain": true,
    "cost": "light",
    "pages": [
      {
        "name": "Detail",
        "owner": "module",
        "params": [
          7,
          6,
          8
        ],
        "part": 0,
        "parts": 2
      },
      {
        "name": "Detail",
        "owner": "module",
        "params": [
          4,
          10,
          9
        ],
        "part": 1,
        "parts": 2
      }
    ],
    "params": [
      {
        "param": 0,
        "name": "Amount",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.35,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "level",
        "help": {
          "what": "How much of the sound gets squeezed. Turning it up lowers the level at which the compressor starts to work, from the loudest peaks only down to almost everything.",
          "listen": "The level stays about the same while the sound gets thicker and steadier: quiet details come up, loud hits stop jumping out, and the whole part sits still in the mix.",
          "when": "A little to hold a drum bus or a whole mix together, more to flatten a bass or a vocal line, a lot for a squashed, exciting room-mic sound."
        }
      },
      {
        "param": 2,
        "name": "Attack",
        "unit": "seconds",
        "min": 0.0001,
        "max": 0.1,
        "curve": "exponential",
        "default": 0.6667,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "envelope",
        "help": {
          "what": "How quickly it grabs a sound that gets loud. Fast clamps the hit; slow lets the punch through before it squeezes.",
          "listen": "Turned to fast, the front of each drum hit is flattened and the sound goes soft and close. Turned to slow, the click of the kick and the crack of the snare jump out, and only what follows is held down.",
          "when": "Slow on drums and plucks to make them punchy, fast on a bass, a vocal or a pad to keep it perfectly even."
        }
      },
      {
        "param": 3,
        "name": "Release",
        "unit": "seconds",
        "min": 0.05,
        "max": 1.5,
        "curve": "exponential",
        "default": 0.5268,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "envelope",
        "help": {
          "what": "How quickly it lets go once the sound gets quieter again.",
          "listen": "Short lets the level spring back between hits, which pumps and breathes with the beat. Long holds it down smoothly, which glues things together but can flatten the groove.",
          "when": "Set it so the level is back just before the next hit: shorter for fast beats, longer for slow songs and whole mixes."
        }
      },
      {
        "param": 1,
        "name": "Ratio",
        "unit": "none",
        "min": 1.0,
        "max": 20.0,
        "curve": "exponential",
        "default": 0.3667,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "level",
        "help": {
          "what": "How firmly it holds back what is too loud. Low leans gently on the sound; high hardly lets anything past.",
          "listen": "At 2 it is a gentle hand that you hear as glue more than squeezing. At 4 the part is clearly held in place. At 10 and above loud hits are stopped dead and the sound starts to pump.",
          "when": "Low for a whole mix or a drum bus, middle for a bass or a vocal, high for pumping, ducking and smashed drums."
        }
      },
      {
        "param": 7,
        "name": "Character",
        "unit": "none",
        "min": 0.0,
        "max": 1.0,
        "curve": "linear",
        "default": 1.0,
        "steps": 2,
        "labels": [
          "Clean",
          "Glue"
        ],
        "main": false,
        "visual": "waveform",
        "help": {
          "what": "Clean only changes the level. Glue adds a gentle warmth after the compressor that rounds off the loudest peaks.",
          "listen": "On quiet parts you hear no difference. On loud hits Glue softens the sharp edge and makes the sound a little thicker and warmer, like gear that is being pushed.",
          "when": "Glue on drums, buses and the whole mix; Clean when the compressor must be invisible, as when ducking a pad under the kick."
        }
      },
      {
        "param": 6,
        "name": "Low cut",
        "unit": "hertz",
        "min": 20.0,
        "max": 500.0,
        "curve": "exponential",
        "default": 0.0,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "response",
        "help": {
          "what": "Below this pitch the compressor stops listening. It still squeezes the whole sound, but deep bass no longer makes it react.",
          "listen": "With it up, the kick and the bass stop pulling the rest of the mix down with every hit, so cymbals and voices stay steady.",
          "when": "On a whole mix or a drum bus where the low end makes everything pump. Leave it down when you want the kick to drive the squeeze."
        }
      },
      {
        "param": 8,
        "name": "Auto release",
        "unit": "none",
        "min": 0.0,
        "max": 1.0,
        "curve": "linear",
        "default": 1.0,
        "steps": 2,
        "labels": [
          "Off",
          "On"
        ],
        "main": false,
        "visual": "envelope",
        "help": {
          "what": "Lets the compressor choose its own release: short hits are let go quickly, long loud passages are let go slowly.",
          "listen": "Single drum hits bounce back at once, while a loud chorus is eased out of the squeeze without a jump in level. The pumping goes and the movement feels natural.",
          "when": "On for drum buses and whole mixes. Off when the release must keep exact time, as for pumping in time with the beat."
        }
      },
      {
        "param": 4,
        "name": "Knee",
        "unit": "decibels",
        "min": 0.0,
        "max": 24.0,
        "curve": "linear",
        "default": 0.25,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "level",
        "help": {
          "what": "How gradually the compressor starts to work as the sound gets close to the point where it squeezes.",
          "listen": "A hard knee grabs suddenly and you hear it switch on. A soft knee eases in, so the squeeze is almost impossible to notice.",
          "when": "Soft for mixes, buses and voices. Hard for drums and ducking, where you want to hear it bite."
        }
      },
      {
        "param": 10,
        "name": "Average",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.3,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "level",
        "help": {
          "what": "Whether the compressor reacts to every sharp peak or to how loud the sound is on average.",
          "listen": "Low catches every spike and holds drums tightly. High ignores the sharp clicks and follows the body of the sound, which feels smoother and more natural.",
          "when": "Low for drums and anything spiky, higher for a bass, a vocal, a pad or a whole mix."
        }
      },
      {
        "param": 9,
        "name": "Make-up",
        "unit": "decibels",
        "min": -12.0,
        "max": 12.0,
        "curve": "linear",
        "default": 0.5,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "level",
        "help": {
          "what": "Turns the level up or down after the squeeze. The compressor already keeps its level about the same by itself; this is for fine matching.",
          "listen": "Raising it makes the compressed part louder than before; lowering it tucks it back. Toggle the compressor off and on and set this so the level does not jump.",
          "when": "To match the bypassed level, or to make a smashed parallel copy sit right when mixed in quietly."
        }
      }
    ]
  },
  {
    "id": "lp.space",
    "name": "Space",
    "kind": "effect",
    "teaches": "an endless wash of sound",
    "help": {
      "what": "An endless, drifting wash: a huge, blurred space that keeps the sound hanging long after it stops.",
      "listen": "Every note dissolves into a cloud. Sustain lets it hang almost forever, Drift makes it sway and shimmer, Lo-fi grinds the tail coarser.",
      "when": "Ambient pads, drones, transitions and endings. Send it a little and let it fill the background."
    },
    "one_shot": false,
    "sidechain": false,
    "cost": "light",
    "pages": [
      {
        "name": "Texture",
        "owner": "module",
        "params": [
          4
        ],
        "part": 0,
        "parts": 1
      }
    ],
    "params": [
      {
        "param": 0,
        "name": "Size",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 1.0,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "envelope",
        "help": {
          "what": "How big the space is, from a large room to something far bigger than any building.",
          "listen": "Small answers quickly and close; large waits before it blooms, and every echo is further apart. Turning it while the wash rings makes a crash that melts into the space.",
          "when": "Small for drums and short notes, large for pads, single held notes and breakdowns. Set it before you play rather than while you play."
        }
      },
      {
        "param": 1,
        "name": "Sustain",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.4,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "envelope",
        "help": {
          "what": "How long the wash keeps ringing after the sound stops, from about a second up to a minute.",
          "listen": "Low lets each new note wash the old one away; high piles every note into one cloud that hangs on, and new sound only gently joins it.",
          "when": "Low on busy parts so they stay clear, high when one note or chord should float on and on under everything."
        }
      },
      {
        "param": 2,
        "name": "Drift",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.7,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "modulation",
        "help": {
          "what": "How much the pitch of the wash slowly wavers, left and right in turn.",
          "listen": "None keeps the tail perfectly in tune; a little makes it shimmer and spread wide like a chorus; a lot makes it swim and go seasick.",
          "when": "A little on almost everything, to keep a long tail alive. Turn it down on piano and bells that must stay in tune."
        }
      },
      {
        "param": 3,
        "name": "Tone",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.34,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "response",
        "help": {
          "what": "How bright the wash is, both the sound going in and the tail coming out.",
          "listen": "Low is dark and distant, like hearing a room through a wall; high is airy and sparkling.",
          "when": "Darken it when the tail hisses over the hats or crowds a vocal; brighten it for glassy pads and cathedral blooms."
        }
      },
      {
        "param": 4,
        "name": "Lo-fi",
        "unit": "none",
        "min": 0.0,
        "max": 4.0,
        "curve": "linear",
        "default": 0.0,
        "steps": 5,
        "labels": [
          "Off",
          "Light",
          "Medium",
          "Heavy",
          "Extreme"
        ],
        "main": false,
        "visual": "response",
        "help": {
          "what": "Runs the space at a lower sample rate, which makes it darker, grainier and much bigger.",
          "listen": "Each step down the tail loses its top, gains a soft graininess and stretches out, until the space feels the size of the sky.",
          "when": "Off for a clean wash. Turn it up for old, dusty, enormous ambience, or under a pad that should feel far away."
        }
      }
    ]
  },
  {
    "id": "lp.resonator",
    "name": "Resonator",
    "kind": "effect",
    "teaches": "tuned strings and plates that ring with the sound",
    "help": {
      "what": "Tuned strings or a metal plate that ring along with whatever goes in, turning drums and noise into notes and chords.",
      "listen": "Hits come out as pitched, ringing tones. Note sets the key they ring in, Structure the chord or the metal, Damping how long they sing.",
      "when": "Turn a drum loop into a melodic texture, add a bell-like halo to plucks, or make noise sing in the song's key."
    },
    "one_shot": false,
    "sidechain": false,
    "cost": "heavy",
    "pages": [
      {
        "name": "Tuning",
        "owner": "module",
        "params": [
          0
        ],
        "part": 0,
        "parts": 1
      },
      {
        "name": "Tone",
        "owner": "module",
        "params": [
          5,
          6
        ],
        "part": 0,
        "parts": 1
      }
    ],
    "params": [
      {
        "param": 0,
        "name": "Model",
        "unit": "none",
        "min": 0.0,
        "max": 2.0,
        "curve": "linear",
        "default": 0.0,
        "steps": 3,
        "labels": [
          "Plate",
          "Strings",
          "One string"
        ],
        "main": false,
        "visual": "waveform",
        "help": {
          "what": "What kind of object the sound sets ringing: a struck plate or bar, a set of strings tuned to a chord, or a single string.",
          "listen": "Plate rings like a marimba, a bell or a metal sheet. Strings shimmer like a harp or piano left open while someone plays beside it. One string twangs and buzzes like a plucked guitar or sitar string.",
          "when": "Plate to turn drums into tuned percussion, Strings to put a chord behind anything, One string for a drone or a twangy, buzzing edge."
        }
      },
      {
        "param": 1,
        "name": "Note",
        "unit": "none",
        "min": 24.0,
        "max": 72.0,
        "curve": "linear",
        "default": 0.5,
        "steps": 49,
        "labels": [
          "C1",
          "C#1",
          "D1",
          "D#1",
          "E1",
          "F1",
          "F#1",
          "G1",
          "G#1",
          "A1",
          "A#1",
          "B1",
          "C2",
          "C#2",
          "D2",
          "D#2",
          "E2",
          "F2",
          "F#2",
          "G2",
          "G#2",
          "A2",
          "A#2",
          "B2",
          "C3",
          "C#3",
          "D3",
          "D#3",
          "E3",
          "F3",
          "F#3",
          "G3",
          "G#3",
          "A3",
          "A#3",
          "B3",
          "C4",
          "C#4",
          "D4",
          "D#4",
          "E4",
          "F4",
          "F#4",
          "G4",
          "G#4",
          "A4",
          "A#4",
          "B4",
          "C5"
        ],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "The pitch the resonator rings at, as a note name.",
          "listen": "Every hit that passes through now sounds this note. Move it and the whole ringing moves up or down with it.",
          "when": "Set it to the key of your song (the first note of the scale) and the ringing fits the music. Low notes for a deep body, high ones for a bright chime."
        }
      },
      {
        "param": 2,
        "name": "Structure",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.25,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "Plate: how far the overtones stray from a pure note. Strings: which chord they are tuned to. One string: how stiff and buzzy it is.",
          "listen": "Plate goes from hollow wood through a clean marimba near a quarter to bells and gongs. Strings step from octaves through fifths and minor to major chords. One string buzzes like a sitar at the left and turns stiff and metallic at the right.",
          "when": "Keep the plate near a quarter for notes that sit in tune with the song, go further right for bells and metal. Pick a strings chord that matches the song's chord."
        }
      },
      {
        "param": 3,
        "name": "Brightness",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.5,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "response",
        "help": {
          "what": "How much of the high part of the sound reaches the resonator, and how long its high overtones ring.",
          "listen": "Low is soft and muffled, like felt hammers or a wooden box. High is sparkling and glassy, with a clear attack.",
          "when": "Low under busy drums so the ringing stays warm; high for bells, glass and anything that should cut through."
        }
      },
      {
        "param": 4,
        "name": "Damping",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.6,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "envelope",
        "help": {
          "what": "How long the resonator keeps ringing after each hit, from a short knock to a long, singing tail.",
          "listen": "Low gives a dry, woody tap that stops at once. High lets every hit ring on and pile up into a hum that sustains the note.",
          "when": "Low to give drums a tuned body without blurring the beat; high for drones, washes and pads. On Strings the upper strings always ring a little longer."
        }
      },
      {
        "param": 5,
        "name": "Position",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.7,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "waveform",
        "help": {
          "what": "Where the plate is struck or where the string is listened to, from the edge towards the middle.",
          "listen": "At the left the tone is full and bright and both sides sound alike. Turning right hollows out some overtones and spreads the sound wider between left and right.",
          "when": "Small changes colour the tone like moving a microphone along a guitar. Turn it right for a wider, more hollow ring."
        }
      },
      {
        "param": 6,
        "name": "Width",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.6,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "level",
        "help": {
          "what": "How far the two sides of the resonator spread apart.",
          "listen": "At zero the ringing sits in the middle. Turned up, the low and high overtones, or the two pickups of the strings, move to opposite sides and the sound opens out.",
          "when": "Wide on a send or under pads, narrower when the resonator belongs to one drum or a bass that must stay centred."
        }
      }
    ]
  },
  {
    "id": "lp.grain",
    "name": "Grain",
    "kind": "effect",
    "teaches": "granular texture: freezes and scatters what passes",
    "help": {
      "what": "It chops what comes in into tiny grains and scatters, stretches or freezes them into a cloud of texture.",
      "listen": "The sound smears and glitters. Size sets how long each grain is, Density how many play, Freeze holds the moment and plays it on and on.",
      "when": "Atmospheres from any part, stutters and glitches, or a frozen chord to play over."
    },
    "one_shot": false,
    "sidechain": false,
    "cost": "heavy",
    "pages": [
      {
        "name": "Pitch",
        "owner": "module",
        "params": [
          4,
          5
        ],
        "part": 0,
        "parts": 1
      },
      {
        "name": "Space",
        "owner": "module",
        "params": [
          6,
          7,
          8
        ],
        "part": 0,
        "parts": 1
      }
    ],
    "params": [
      {
        "param": 0,
        "name": "Position",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.25,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "waveform",
        "help": {
          "what": "How far back in time the grains reach into the last three seconds of sound the effect has recorded.",
          "listen": "At the left the grains replay what was just played, so the cloud follows the music closely. Turning right, they reach further back, so the cloud lags behind and mixes in what was played a moment ago.",
          "when": "Low to thicken a part as it plays; high to make an echo-like smear of the bar before, or to dig around in a frozen recording."
        }
      },
      {
        "param": 1,
        "name": "Size",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.5,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "envelope",
        "help": {
          "what": "How long each grain is, from a thirtieth of a second to half a second.",
          "listen": "Short grains turn the sound into a buzzing, fluttering spray. Long grains keep whole notes and chords recognisable, so the cloud sounds like slow, overlapping copies of the music.",
          "when": "Short for glitches and textures, long for pads and smooth smears of chords."
        }
      },
      {
        "param": 2,
        "name": "Density",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.25,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "modulation",
        "help": {
          "what": "How many grains play at once and how they are timed: left of the middle in a steady stream, right of it at random moments. Further from the middle, more overlap.",
          "listen": "Near the middle you hear single grains with gaps, like a stutter. Towards either end they pile up into a cloud: steady and a little mechanical on the left, scattered and alive on the right.",
          "when": "Just right of the middle for glitchy, random stutters; either end for a dense wash; the left half when the grains should keep an even pulse."
        }
      },
      {
        "param": 3,
        "name": "Texture",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.6,
        "steps": null,
        "labels": [],
        "main": true,
        "visual": "envelope",
        "help": {
          "what": "The shape of each grain's fade in and out, and in the last quarter a blur that smears the grains together.",
          "listen": "At the left grains start and stop abruptly, with a clicky, chopped edge. Towards three quarters they fade in and out softly. In the last quarter the grains melt into a diffuse haze.",
          "when": "Low for hard, rhythmic chops; around the middle for smooth clouds; high for soft, blurred ambience."
        }
      },
      {
        "param": 4,
        "name": "Pitch",
        "unit": "semitones",
        "min": -24.0,
        "max": 24.0,
        "curve": "linear",
        "default": 0.5,
        "steps": 49,
        "labels": [],
        "main": false,
        "visual": "waveform",
        "help": {
          "what": "How far each grain is played up or down, in semitones, up to two octaves either way.",
          "listen": "Up makes the cloud shimmer above the music, down makes it rumble below. Twelve is one octave and seven a fifth, so those steps stay in tune with the song.",
          "when": "+12 or +7 for a shimmering halo, -12 for a deep shadow under a part; keep it at 0 to thicken without changing the notes. Pitched grains sound smoothest with Density right of the middle."
        }
      },
      {
        "param": 5,
        "name": "Freeze",
        "unit": "none",
        "min": 0.0,
        "max": 1.0,
        "curve": "linear",
        "default": 0.0,
        "steps": 2,
        "labels": [
          "Off",
          "On"
        ],
        "main": false,
        "visual": "level",
        "help": {
          "what": "Stops recording, so the grains keep playing the sound that is in the effect at that moment, however the music changes.",
          "listen": "Switch it on and the cloud holds on to what it heard and keeps playing it as a frozen, shimmering pad, even if the track goes quiet. When the song stops, a frozen cloud plays on for a few seconds and then fades away.",
          "when": "Lock it on a single step to catch one chord or hit and hold it under the following bars. While frozen, Feedback adds reverb instead of feeding the cloud back."
        }
      },
      {
        "param": 6,
        "name": "Spread",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.6,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "level",
        "help": {
          "what": "How far the grains are scattered between left and right.",
          "listen": "At zero every grain sits in the middle. Turned up, each grain lands somewhere different between the speakers, and the cloud sparkles across the stereo field.",
          "when": "High for wide pads and ambient washes; low when the effect belongs to one sound that must stay centred."
        }
      },
      {
        "param": 7,
        "name": "Feedback",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.0,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "level",
        "help": {
          "what": "How much of the cloud is fed back into the recording, so grains of grains build up.",
          "listen": "A little makes the cloud linger and blur into itself. A lot makes it sustain and grow on its own; with Pitch away from 0 the copies climb or fall further each time, like an endless staircase.",
          "when": "Low to medium for a longer, thicker cloud; high for self-sustaining drones. Turn it down if the cloud gets too busy."
        }
      },
      {
        "param": 8,
        "name": "Reverb",
        "unit": "percent",
        "min": 0.0,
        "max": 100.0,
        "curve": "linear",
        "default": 0.3,
        "steps": null,
        "labels": [],
        "main": false,
        "visual": "level",
        "help": {
          "what": "How much of the effect's own reverb surrounds the cloud.",
          "listen": "Low keeps the grains dry and close. High wraps them in a long, dark, shimmering hall that keeps ringing after the grains stop.",
          "when": "Some reverb makes the cloud sound finished on its own; turn it high for ambient washes and on a send bus."
        }
      }
    ]
  }
];

export const catalogShell: ModuleView = {
  "id": "lp.shell",
  "name": "Shape",
  "kind": "effect",
  "teaches": "filter and loudness over time",
  "help": null,
  "one_shot": false,
  "sidechain": false,
  "cost": "light",
  "pages": [
    {
      "name": "Filter",
      "owner": "module",
      "params": [
        0,
        3,
        12
      ],
      "part": 0,
      "parts": 1
    },
    {
      "name": "Envelope",
      "owner": "module",
      "params": [
        5,
        6
      ],
      "part": 0,
      "parts": 1
    },
    {
      "name": "Voice",
      "owner": "module",
      "params": [
        8,
        9,
        10,
        11
      ],
      "part": 0,
      "parts": 1
    }
  ],
  "params": [
    {
      "param": 0,
      "name": "Filter",
      "unit": "none",
      "min": 0.0,
      "max": 3.0,
      "curve": "linear",
      "default": 0.0,
      "steps": 4,
      "labels": [
        "Low-pass",
        "High-pass",
        "Band-pass",
        "Ladder low-pass"
      ],
      "main": false,
      "visual": "response",
      "help": {
        "what": "Chooses which side of the sound the filter keeps: the lows, the highs, or a band in between. The ladder is a steeper, warmer low-pass.",
        "listen": "Low-pass darkens, high-pass thins, band-pass sounds like a telephone. The ladder cuts the highs twice as hard, keeps a round bottom and whistles on its own when resonance is near the top.",
        "when": "Low-pass for clean, even tones. High-pass to clear room for the bass. Band-pass when a part should sit in one narrow place. The ladder for fat basses, squelchy leads and sweeps that sing."
      }
    },
    {
      "param": 1,
      "name": "Cutoff",
      "unit": "hertz",
      "min": 20.0,
      "max": 20000.0,
      "curve": "exponential",
      "default": 1.0,
      "steps": null,
      "labels": [],
      "main": true,
      "visual": "response",
      "help": {
        "what": "Sets the frequency where the filter starts taking sound away.",
        "listen": "Turn it down and the edge goes first, then the body, until only a thud is left.",
        "when": "Reach for it first. Bright parts come forward, dark parts step back."
      }
    },
    {
      "param": 2,
      "name": "Resonance",
      "unit": "percent",
      "min": 0.0,
      "max": 100.0,
      "curve": "linear",
      "default": 0.0,
      "steps": null,
      "labels": [],
      "main": true,
      "visual": "response",
      "help": {
        "what": "Boosts the sound right at the cutoff.",
        "listen": "A whistle that follows the cutoff as you move it, and a thinner low end.",
        "when": "A little adds definition. A lot, with a moving cutoff, is the acid sound."
      }
    },
    {
      "param": 3,
      "name": "Key track",
      "unit": "percent",
      "min": 0.0,
      "max": 100.0,
      "curve": "linear",
      "default": 0.0,
      "steps": null,
      "labels": [],
      "main": false,
      "visual": "response",
      "help": {
        "what": "Opens the filter for higher notes and closes it for lower ones.",
        "listen": "At zero, high notes sound duller than low ones. At full, every note has the same colour.",
        "when": "Raise it when the top of a melody disappears."
      }
    },
    {
      "param": 4,
      "name": "Attack",
      "unit": "seconds",
      "min": 0.001,
      "max": 5.0,
      "curve": "exponential",
      "default": 0.1,
      "steps": null,
      "labels": [],
      "main": true,
      "visual": "envelope",
      "help": {
        "what": "The time a note takes to reach full loudness.",
        "listen": "Short attacks click into place. Long ones swell in after the beat.",
        "when": "Short for anything rhythmic, long for pads that should not announce themselves."
      }
    },
    {
      "param": 5,
      "name": "Decay",
      "unit": "seconds",
      "min": 0.005,
      "max": 5.0,
      "curve": "exponential",
      "default": 0.6,
      "steps": null,
      "labels": [],
      "main": false,
      "visual": "envelope",
      "help": {
        "what": "The time a note takes to fall from its peak to the sustain level.",
        "listen": "With low sustain, a short decay is a pluck and a long one is a fading bell.",
        "when": "Use it with low sustain to decide how long a stab lasts, however long the step is."
      }
    },
    {
      "param": 6,
      "name": "Sustain",
      "unit": "percent",
      "min": 0.0,
      "max": 100.0,
      "curve": "linear",
      "default": 0.8,
      "steps": null,
      "labels": [],
      "main": false,
      "visual": "envelope",
      "help": {
        "what": "The loudness a note settles at while it is held.",
        "listen": "At zero a held note dies away by itself. At full it stays until you let go.",
        "when": "Low for plucks and stabs, high for bass lines and pads."
      }
    },
    {
      "param": 7,
      "name": "Release",
      "unit": "seconds",
      "min": 0.005,
      "max": 10.0,
      "curve": "exponential",
      "default": 0.45,
      "steps": null,
      "labels": [],
      "main": true,
      "visual": "envelope",
      "help": {
        "what": "The time a note takes to fade after it ends.",
        "listen": "Short stops dead. Long lets notes overlap into each other.",
        "when": "Lengthen it to smooth chord changes, shorten it when the groove gets muddy."
      }
    },
    {
      "param": 8,
      "name": "Velocity",
      "unit": "percent",
      "min": 0.0,
      "max": 100.0,
      "curve": "linear",
      "default": 0.7,
      "steps": null,
      "labels": [],
      "main": false,
      "visual": "level",
      "help": {
        "what": "How much playing harder makes the note louder.",
        "listen": "At zero every step is equally loud. Higher, and the accents start to breathe.",
        "when": "Keep it up for anything played by a person, or meant to sound like it."
      }
    },
    {
      "param": 9,
      "name": "Glide",
      "unit": "seconds",
      "min": 0.0,
      "max": 1.0,
      "curve": "linear",
      "default": 0.0,
      "steps": null,
      "labels": [],
      "main": false,
      "visual": "modulation",
      "help": {
        "what": "The time the pitch takes to slide from one note to the next.",
        "listen": "A slur between notes instead of a step.",
        "when": "Short for a hint of movement in a bass, long for a lead that swoops."
      }
    },
    {
      "param": 10,
      "name": "Voices",
      "unit": "none",
      "min": 0.0,
      "max": 2.0,
      "curve": "linear",
      "default": 0.0,
      "steps": 3,
      "labels": [
        "Poly",
        "Mono",
        "Legato"
      ],
      "main": false,
      "visual": "level",
      "help": {
        "what": "Whether notes sound together, replace each other, or replace each other without starting again.",
        "listen": "Poly lets chords ring. Mono cuts each note off. Legato joins overlapping notes into one.",
        "when": "Poly for chords, mono for bass, legato for leads that glide."
      }
    },
    {
      "param": 11,
      "name": "Level",
      "unit": "decibels",
      "min": -48.0,
      "max": 12.0,
      "curve": "linear",
      "default": 0.8,
      "steps": null,
      "labels": [],
      "main": false,
      "visual": "level",
      "help": {
        "what": "The instrument's own loudness, before the track's fader.",
        "listen": "Only the loudness changes, unless an effect on the track reacts to it.",
        "when": "Use it to match a preset to the others, then mix with the fader."
      }
    },
    {
      "param": 12,
      "name": "Drive",
      "unit": "percent",
      "min": 0.0,
      "max": 100.0,
      "curve": "linear",
      "default": 0.0,
      "steps": null,
      "labels": [],
      "main": false,
      "visual": "waveform",
      "help": {
        "what": "Pushes the sound into the filter harder, so it saturates like an overdriven circuit.",
        "listen": "A little adds warmth and weight; a lot growls and thickens, and the resonance turns gritty instead of shrill.",
        "when": "On basses and leads that should snarl, especially with the ladder. Leave it at zero for clean pads and keys."
      }
    }
  ]
};
