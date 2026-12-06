// Generated from the Rust core by `lp-cli generate`. Do not edit.

export const checked = ["Action","Event","Telemetry","BridgeMessage","AppMessage"] as const;

export const schema = {
  "$defs": {
    "Action": {
      "oneOf": [
        {
          "properties": {
            "type": {
              "const": "start",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "engine_ready",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "save",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "now_ms": {
              "format": "uint64",
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "tick",
              "type": "string"
            }
          },
          "required": [
            "type",
            "now_ms"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "new_song",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "song": {
              "$ref": "#/$defs/SongId"
            },
            "type": {
              "const": "open_song",
              "type": "string"
            }
          },
          "required": [
            "type",
            "song"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "close_song",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "song": {
              "$ref": "#/$defs/SongId"
            },
            "type": {
              "const": "delete_song",
              "type": "string"
            }
          },
          "required": [
            "type",
            "song"
          ],
          "type": "object"
        },
        {
          "properties": {
            "name": {
              "type": "string"
            },
            "song": {
              "$ref": "#/$defs/SongId"
            },
            "type": {
              "const": "rename_song",
              "type": "string"
            }
          },
          "required": [
            "type",
            "song",
            "name"
          ],
          "type": "object"
        },
        {
          "properties": {
            "song": {
              "$ref": "#/$defs/SongId"
            },
            "type": {
              "const": "preview_song",
              "type": "string"
            }
          },
          "required": [
            "type",
            "song"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "stop_preview",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "song": {
              "$ref": "#/$defs/SongId"
            },
            "type": {
              "const": "export_song",
              "type": "string"
            }
          },
          "required": [
            "type",
            "song"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "import_song",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "play",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "stop",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "cbpm": {
              "format": "uint32",
              "minimum": 0,
              "type": "integer"
            },
            "gesture_id": {
              "anyOf": [
                {
                  "$ref": "#/$defs/GestureId"
                },
                {
                  "type": "null"
                }
              ],
              "default": null
            },
            "type": {
              "const": "set_tempo",
              "type": "string"
            }
          },
          "required": [
            "type",
            "cbpm"
          ],
          "type": "object"
        },
        {
          "properties": {
            "at_ms": {
              "format": "double",
              "type": "number"
            },
            "type": {
              "const": "tap_tempo",
              "type": "string"
            }
          },
          "required": [
            "type",
            "at_ms"
          ],
          "type": "object"
        },
        {
          "properties": {
            "on": {
              "type": "boolean"
            },
            "type": {
              "const": "set_scale_lock",
              "type": "string"
            }
          },
          "required": [
            "type",
            "on"
          ],
          "type": "object"
        },
        {
          "properties": {
            "by": {
              "format": "int8",
              "maximum": 127,
              "minimum": -128,
              "type": "integer"
            },
            "type": {
              "const": "shift_octave",
              "type": "string"
            }
          },
          "required": [
            "type",
            "by"
          ],
          "type": "object"
        },
        {
          "properties": {
            "by": {
              "format": "int8",
              "maximum": 127,
              "minimum": -128,
              "type": "integer"
            },
            "type": {
              "const": "shift_pad_bank",
              "type": "string"
            }
          },
          "required": [
            "type",
            "by"
          ],
          "type": "object"
        },
        {
          "properties": {
            "key": {
              "$ref": "#/$defs/Key"
            },
            "type": {
              "const": "set_key",
              "type": "string"
            }
          },
          "required": [
            "type",
            "key"
          ],
          "type": "object"
        },
        {
          "properties": {
            "address": {
              "$ref": "#/$defs/ParamAddress"
            },
            "gesture_id": {
              "anyOf": [
                {
                  "$ref": "#/$defs/GestureId"
                },
                {
                  "type": "null"
                }
              ],
              "default": null
            },
            "type": {
              "const": "set_param",
              "type": "string"
            },
            "value": {
              "format": "float",
              "type": "number"
            }
          },
          "required": [
            "type",
            "address",
            "value"
          ],
          "type": "object"
        },
        {
          "properties": {
            "gesture_id": {
              "anyOf": [
                {
                  "$ref": "#/$defs/GestureId"
                },
                {
                  "type": "null"
                }
              ],
              "default": null
            },
            "row": {
              "$ref": "#/$defs/RowId"
            },
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "put_step",
              "type": "string"
            },
            "velocity": {
              "default": null,
              "format": "float",
              "type": [
                "number",
                "null"
              ]
            }
          },
          "required": [
            "type",
            "track",
            "row",
            "step"
          ],
          "type": "object"
        },
        {
          "properties": {
            "gesture_id": {
              "anyOf": [
                {
                  "$ref": "#/$defs/GestureId"
                },
                {
                  "type": "null"
                }
              ],
              "default": null
            },
            "row": {
              "$ref": "#/$defs/RowId"
            },
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "clear_step",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "row",
            "step"
          ],
          "type": "object"
        },
        {
          "properties": {
            "gesture_id": {
              "anyOf": [
                {
                  "$ref": "#/$defs/GestureId"
                },
                {
                  "type": "null"
                }
              ],
              "default": null
            },
            "pitch": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "put_note",
              "type": "string"
            },
            "velocity": {
              "default": null,
              "format": "float",
              "type": [
                "number",
                "null"
              ]
            }
          },
          "required": [
            "type",
            "track",
            "step",
            "pitch"
          ],
          "type": "object"
        },
        {
          "properties": {
            "gesture_id": {
              "anyOf": [
                {
                  "$ref": "#/$defs/GestureId"
                },
                {
                  "type": "null"
                }
              ],
              "default": null
            },
            "pitch": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "remove_note",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "step",
            "pitch"
          ],
          "type": "object"
        },
        {
          "properties": {
            "gesture_id": {
              "anyOf": [
                {
                  "$ref": "#/$defs/GestureId"
                },
                {
                  "type": "null"
                }
              ],
              "default": null
            },
            "pitch": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": [
                "integer",
                "null"
              ]
            },
            "row": {
              "$ref": "#/$defs/RowId"
            },
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "set_step_velocity",
              "type": "string"
            },
            "velocity": {
              "format": "float",
              "type": "number"
            }
          },
          "required": [
            "type",
            "track",
            "row",
            "step",
            "velocity"
          ],
          "type": "object"
        },
        {
          "properties": {
            "gesture_id": {
              "anyOf": [
                {
                  "$ref": "#/$defs/GestureId"
                },
                {
                  "type": "null"
                }
              ],
              "default": null
            },
            "length_steps": {
              "format": "float",
              "type": "number"
            },
            "pitch": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": [
                "integer",
                "null"
              ]
            },
            "row": {
              "$ref": "#/$defs/RowId"
            },
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "resize_note",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "row",
            "step",
            "length_steps"
          ],
          "type": "object"
        },
        {
          "properties": {
            "gesture_id": {
              "anyOf": [
                {
                  "$ref": "#/$defs/GestureId"
                },
                {
                  "type": "null"
                }
              ],
              "default": null
            },
            "mode": {
              "$ref": "#/$defs/LockMode"
            },
            "param": {
              "$ref": "#/$defs/ParamId"
            },
            "row": {
              "$ref": "#/$defs/RowId"
            },
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "target": {
              "$ref": "#/$defs/ParamTarget"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "write_lock",
              "type": "string"
            },
            "value": {
              "format": "float",
              "type": "number"
            }
          },
          "required": [
            "type",
            "track",
            "row",
            "step",
            "target",
            "param",
            "value",
            "mode"
          ],
          "type": "object"
        },
        {
          "properties": {
            "param": {
              "$ref": "#/$defs/ParamId"
            },
            "row": {
              "$ref": "#/$defs/RowId"
            },
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "target": {
              "$ref": "#/$defs/ParamTarget"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "clear_lock",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "row",
            "step",
            "target",
            "param"
          ],
          "type": "object"
        },
        {
          "properties": {
            "instrument": {
              "$ref": "#/$defs/InstrumentId"
            },
            "module": {
              "type": "string"
            },
            "type": {
              "const": "set_engine",
              "type": "string"
            }
          },
          "required": [
            "type",
            "instrument",
            "module"
          ],
          "type": "object"
        },
        {
          "properties": {
            "instrument": {
              "$ref": "#/$defs/InstrumentId"
            },
            "preset": {
              "$ref": "#/$defs/PresetId"
            },
            "type": {
              "const": "apply_preset",
              "type": "string"
            }
          },
          "required": [
            "type",
            "instrument",
            "preset"
          ],
          "type": "object"
        },
        {
          "properties": {
            "role": {
              "$ref": "#/$defs/TrackRole"
            },
            "type": {
              "const": "add_track",
              "type": "string"
            }
          },
          "required": [
            "type",
            "role"
          ],
          "type": "object"
        },
        {
          "properties": {
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "remove_track",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track"
          ],
          "type": "object"
        },
        {
          "properties": {
            "mute": {
              "type": "boolean"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "set_track_mute",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "mute"
          ],
          "type": "object"
        },
        {
          "properties": {
            "solo": {
              "type": "boolean"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "set_track_solo",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "solo"
          ],
          "type": "object"
        },
        {
          "properties": {
            "pattern": {
              "$ref": "#/$defs/PatternId"
            },
            "type": {
              "const": "select_pattern",
              "type": "string"
            }
          },
          "required": [
            "type",
            "pattern"
          ],
          "type": "object"
        },
        {
          "properties": {
            "bars": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "meter": {
              "$ref": "#/$defs/Meter"
            },
            "type": {
              "const": "new_pattern",
              "type": "string"
            }
          },
          "required": [
            "type",
            "meter",
            "bars"
          ],
          "type": "object"
        },
        {
          "properties": {
            "pattern": {
              "$ref": "#/$defs/PatternId"
            },
            "type": {
              "const": "duplicate_pattern",
              "type": "string"
            }
          },
          "required": [
            "type",
            "pattern"
          ],
          "type": "object"
        },
        {
          "properties": {
            "pattern": {
              "$ref": "#/$defs/PatternId"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "make_unique",
              "type": "string"
            }
          },
          "required": [
            "type",
            "pattern",
            "track"
          ],
          "type": "object"
        },
        {
          "properties": {
            "gesture_id": {
              "anyOf": [
                {
                  "$ref": "#/$defs/GestureId"
                },
                {
                  "type": "null"
                }
              ],
              "default": null
            },
            "pattern": {
              "$ref": "#/$defs/PatternId"
            },
            "percent": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "set_swing",
              "type": "string"
            }
          },
          "required": [
            "type",
            "pattern",
            "percent"
          ],
          "type": "object"
        },
        {
          "properties": {
            "template": {
              "$ref": "#/$defs/TemplateId"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "apply_pattern_template",
              "type": "string"
            }
          },
          "required": [
            "type",
            "template",
            "track"
          ],
          "type": "object"
        },
        {
          "properties": {
            "bass": {
              "anyOf": [
                {
                  "$ref": "#/$defs/PitchClass"
                },
                {
                  "type": "null"
                }
              ]
            },
            "quality": {
              "$ref": "#/$defs/ChordQuality"
            },
            "root": {
              "$ref": "#/$defs/PitchClass"
            },
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "put_chord",
              "type": "string"
            }
          },
          "required": [
            "type",
            "step",
            "root",
            "quality"
          ],
          "type": "object"
        },
        {
          "properties": {
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "remove_chord",
              "type": "string"
            }
          },
          "required": [
            "type",
            "step"
          ],
          "type": "object"
        },
        {
          "properties": {
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "to": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "move_chord",
              "type": "string"
            }
          },
          "required": [
            "type",
            "step",
            "to"
          ],
          "type": "object"
        },
        {
          "properties": {
            "part": {
              "$ref": "#/$defs/ChordPart"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "set_chord_part",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "part"
          ],
          "type": "object"
        },
        {
          "properties": {
            "chords": {
              "$ref": "#/$defs/ChordNotes"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "write_chord_notes",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "chords"
          ],
          "type": "object"
        },
        {
          "properties": {
            "at": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "pattern": {
              "$ref": "#/$defs/PatternId"
            },
            "type": {
              "const": "add_song_row",
              "type": "string"
            }
          },
          "required": [
            "type",
            "pattern",
            "at"
          ],
          "type": "object"
        },
        {
          "properties": {
            "row": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "duplicate_song_row",
              "type": "string"
            }
          },
          "required": [
            "type",
            "row"
          ],
          "type": "object"
        },
        {
          "properties": {
            "row": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "remove_song_row",
              "type": "string"
            }
          },
          "required": [
            "type",
            "row"
          ],
          "type": "object"
        },
        {
          "properties": {
            "by": {
              "format": "int8",
              "maximum": 127,
              "minimum": -128,
              "type": "integer"
            },
            "row": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "shift_song_repeats",
              "type": "string"
            }
          },
          "required": [
            "type",
            "row",
            "by"
          ],
          "type": "object"
        },
        {
          "properties": {
            "row": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "toggle_song_mute",
              "type": "string"
            }
          },
          "required": [
            "type",
            "row",
            "track"
          ],
          "type": "object"
        },
        {
          "properties": {
            "row": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": [
                "integer",
                "null"
              ]
            },
            "type": {
              "const": "select_song_row",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "row": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "play_song",
              "type": "string"
            }
          },
          "required": [
            "type",
            "row"
          ],
          "type": "object"
        },
        {
          "properties": {
            "action": {
              "$ref": "#/$defs/Action"
            },
            "type": {
              "const": "audition",
              "type": "string"
            }
          },
          "required": [
            "type",
            "action"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "stop_audition",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "at_ms": {
              "format": "double",
              "type": "number"
            },
            "controller": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "midi_controller",
              "type": "string"
            },
            "value": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            }
          },
          "required": [
            "type",
            "controller",
            "value",
            "at_ms"
          ],
          "type": "object"
        },
        {
          "properties": {
            "armed": {
              "type": "boolean"
            },
            "type": {
              "const": "set_record_arm",
              "type": "string"
            }
          },
          "required": [
            "type",
            "armed"
          ],
          "type": "object"
        },
        {
          "properties": {
            "amount": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "set_quantise",
              "type": "string"
            }
          },
          "required": [
            "type",
            "amount"
          ],
          "type": "object"
        },
        {
          "properties": {
            "frames": {
              "format": "uint32",
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "set_output_latency",
              "type": "string"
            }
          },
          "required": [
            "type",
            "frames"
          ],
          "type": "object"
        },
        {
          "properties": {
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "focus_track",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track"
          ],
          "type": "object"
        },
        {
          "properties": {
            "insert": {
              "anyOf": [
                {
                  "$ref": "#/$defs/InsertAt"
                },
                {
                  "type": "null"
                }
              ]
            },
            "type": {
              "const": "focus_insert",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "theme": {
              "$ref": "#/$defs/Theme"
            },
            "type": {
              "const": "set_theme",
              "type": "string"
            }
          },
          "required": [
            "type",
            "theme"
          ],
          "type": "object"
        },
        {
          "properties": {
            "gesture_id": {
              "$ref": "#/$defs/GestureId"
            },
            "type": {
              "const": "cancel_gesture",
              "type": "string"
            }
          },
          "required": [
            "type",
            "gesture_id"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "undo",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "redo",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "chain": {
              "$ref": "#/$defs/ChainAddress"
            },
            "module": {
              "type": "string"
            },
            "type": {
              "const": "add_insert",
              "type": "string"
            }
          },
          "required": [
            "type",
            "chain",
            "module"
          ],
          "type": "object"
        },
        {
          "properties": {
            "chain": {
              "$ref": "#/$defs/ChainAddress"
            },
            "slot": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "remove_insert",
              "type": "string"
            }
          },
          "required": [
            "type",
            "chain",
            "slot"
          ],
          "type": "object"
        },
        {
          "properties": {
            "chain": {
              "$ref": "#/$defs/ChainAddress"
            },
            "from": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "to": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "move_insert",
              "type": "string"
            }
          },
          "required": [
            "type",
            "chain",
            "from",
            "to"
          ],
          "type": "object"
        },
        {
          "properties": {
            "bypass": {
              "type": "boolean"
            },
            "chain": {
              "$ref": "#/$defs/ChainAddress"
            },
            "slot": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "set_insert_bypass",
              "type": "string"
            }
          },
          "required": [
            "type",
            "chain",
            "slot",
            "bypass"
          ],
          "type": "object"
        },
        {
          "properties": {
            "chain": {
              "$ref": "#/$defs/ChainAddress"
            },
            "gesture_id": {
              "anyOf": [
                {
                  "$ref": "#/$defs/GestureId"
                },
                {
                  "type": "null"
                }
              ],
              "default": null
            },
            "slot": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "set_insert_wet",
              "type": "string"
            },
            "wet": {
              "format": "float",
              "type": "number"
            }
          },
          "required": [
            "type",
            "chain",
            "slot",
            "wet"
          ],
          "type": "object"
        },
        {
          "properties": {
            "chain": {
              "$ref": "#/$defs/ChainAddress"
            },
            "slot": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "source": {
              "anyOf": [
                {
                  "$ref": "#/$defs/TrackId"
                },
                {
                  "type": "null"
                }
              ]
            },
            "type": {
              "const": "set_insert_sidechain",
              "type": "string"
            }
          },
          "required": [
            "type",
            "chain",
            "slot"
          ],
          "type": "object"
        },
        {
          "properties": {
            "chain": {
              "$ref": "#/$defs/ChainAddress"
            },
            "preset": {
              "$ref": "#/$defs/PresetId"
            },
            "slot": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "apply_insert_preset",
              "type": "string"
            }
          },
          "required": [
            "type",
            "chain",
            "slot",
            "preset"
          ],
          "type": "object"
        },
        {
          "properties": {
            "song": {
              "$ref": "#/$defs/SongId"
            },
            "type": {
              "const": "export_audio",
              "type": "string"
            }
          },
          "required": [
            "type",
            "song"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "cancel_export",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "instrument": {
              "$ref": "#/$defs/InstrumentId"
            },
            "kind": {
              "anyOf": [
                {
                  "$ref": "#/$defs/ModKind"
                },
                {
                  "type": "null"
                }
              ]
            },
            "slot": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "set_mod_slot",
              "type": "string"
            }
          },
          "required": [
            "type",
            "instrument",
            "slot"
          ],
          "type": "object"
        },
        {
          "properties": {
            "instrument": {
              "$ref": "#/$defs/InstrumentId"
            },
            "slot": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "target": {
              "$ref": "#/$defs/ModTarget"
            },
            "type": {
              "const": "set_mod_target",
              "type": "string"
            }
          },
          "required": [
            "type",
            "instrument",
            "slot",
            "target"
          ],
          "type": "object"
        },
        {
          "properties": {
            "held": {
              "type": "boolean"
            },
            "type": {
              "const": "set_fill",
              "type": "string"
            }
          },
          "required": [
            "type",
            "held"
          ],
          "type": "object"
        },
        {
          "properties": {
            "gesture_id": {
              "anyOf": [
                {
                  "$ref": "#/$defs/GestureId"
                },
                {
                  "type": "null"
                }
              ],
              "default": null
            },
            "param": {
              "$ref": "#/$defs/ParamId"
            },
            "row": {
              "$ref": "#/$defs/RowId"
            },
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "to": {
              "default": null,
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": [
                "integer",
                "null"
              ]
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "set_step_param",
              "type": "string"
            },
            "value": {
              "format": "float",
              "type": "number"
            }
          },
          "required": [
            "type",
            "track",
            "row",
            "step",
            "param",
            "value"
          ],
          "type": "object"
        },
        {
          "properties": {
            "condition": {
              "$ref": "#/$defs/Condition"
            },
            "row": {
              "$ref": "#/$defs/RowId"
            },
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "to": {
              "default": null,
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": [
                "integer",
                "null"
              ]
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "set_step_condition",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "row",
            "step",
            "condition"
          ],
          "type": "object"
        },
        {
          "properties": {
            "instrument": {
              "anyOf": [
                {
                  "$ref": "#/$defs/InstrumentId"
                },
                {
                  "type": "null"
                }
              ]
            },
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "to": {
              "default": null,
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": [
                "integer",
                "null"
              ]
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "set_step_instrument",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "step"
          ],
          "type": "object"
        },
        {
          "properties": {
            "gesture_id": {
              "anyOf": [
                {
                  "$ref": "#/$defs/GestureId"
                },
                {
                  "type": "null"
                }
              ],
              "default": null
            },
            "kind": {
              "$ref": "#/$defs/CommandKind"
            },
            "param": {
              "$ref": "#/$defs/ParamId"
            },
            "row": {
              "$ref": "#/$defs/RowId"
            },
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "to": {
              "default": null,
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": [
                "integer",
                "null"
              ]
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "set_step_command",
              "type": "string"
            },
            "value": {
              "format": "float",
              "type": "number"
            }
          },
          "required": [
            "type",
            "track",
            "row",
            "step",
            "kind",
            "param",
            "value"
          ],
          "type": "object"
        },
        {
          "properties": {
            "kind": {
              "$ref": "#/$defs/CommandKind"
            },
            "row": {
              "$ref": "#/$defs/RowId"
            },
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "to": {
              "default": null,
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": [
                "integer",
                "null"
              ]
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "clear_step_command",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "row",
            "step",
            "kind"
          ],
          "type": "object"
        },
        {
          "properties": {
            "from_value": {
              "default": null,
              "format": "float",
              "type": [
                "number",
                "null"
              ]
            },
            "gesture_id": {
              "anyOf": [
                {
                  "$ref": "#/$defs/GestureId"
                },
                {
                  "type": "null"
                }
              ],
              "default": null
            },
            "mode": {
              "$ref": "#/$defs/LockMode"
            },
            "param": {
              "$ref": "#/$defs/ParamId"
            },
            "row": {
              "$ref": "#/$defs/RowId"
            },
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "target": {
              "$ref": "#/$defs/ParamTarget"
            },
            "to": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "to_value": {
              "format": "float",
              "type": "number"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "write_locks",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "row",
            "step",
            "to",
            "target",
            "param",
            "to_value",
            "mode"
          ],
          "type": "object"
        },
        {
          "properties": {
            "param": {
              "$ref": "#/$defs/ParamId"
            },
            "row": {
              "$ref": "#/$defs/RowId"
            },
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "target": {
              "$ref": "#/$defs/ParamTarget"
            },
            "to": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "clear_locks",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "row",
            "step",
            "to",
            "target",
            "param"
          ],
          "type": "object"
        },
        {
          "properties": {
            "gesture_id": {
              "anyOf": [
                {
                  "$ref": "#/$defs/GestureId"
                },
                {
                  "type": "null"
                }
              ],
              "default": null
            },
            "param": {
              "$ref": "#/$defs/ParamId"
            },
            "ramp": {
              "type": "boolean"
            },
            "random": {
              "format": "float",
              "type": "number"
            },
            "row": {
              "$ref": "#/$defs/RowId"
            },
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "target": {
              "$ref": "#/$defs/ParamTarget"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "shape_lock",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "row",
            "step",
            "target",
            "param",
            "ramp",
            "random"
          ],
          "type": "object"
        },
        {
          "properties": {
            "action": {
              "$ref": "#/$defs/Action"
            },
            "turn": {
              "$ref": "#/$defs/TurnId"
            },
            "type": {
              "const": "by_agent",
              "type": "string"
            }
          },
          "required": [
            "type",
            "turn",
            "action"
          ],
          "type": "object"
        },
        {
          "properties": {
            "request": {
              "$ref": "#/$defs/RequestId"
            },
            "type": {
              "const": "approve",
              "type": "string"
            }
          },
          "required": [
            "type",
            "request"
          ],
          "type": "object"
        },
        {
          "properties": {
            "request": {
              "$ref": "#/$defs/RequestId"
            },
            "type": {
              "const": "decline",
              "type": "string"
            }
          },
          "required": [
            "type",
            "request"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "agent_gone",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "show",
              "type": "string"
            },
            "view": {
              "$ref": "#/$defs/View"
            }
          },
          "required": [
            "type",
            "view"
          ],
          "type": "object"
        },
        {
          "properties": {
            "place": {
              "$ref": "#/$defs/OfferPlace"
            },
            "type": {
              "const": "more_offers",
              "type": "string"
            }
          },
          "required": [
            "type",
            "place"
          ],
          "type": "object"
        },
        {
          "properties": {
            "offer": {
              "$ref": "#/$defs/OfferId"
            },
            "place": {
              "$ref": "#/$defs/OfferPlace"
            },
            "type": {
              "const": "take_offer",
              "type": "string"
            }
          },
          "required": [
            "type",
            "place",
            "offer"
          ],
          "type": "object"
        },
        {
          "properties": {
            "instrument": {
              "$ref": "#/$defs/InstrumentId"
            },
            "type": {
              "const": "import_sample",
              "type": "string"
            }
          },
          "required": [
            "type",
            "instrument"
          ],
          "type": "object"
        },
        {
          "properties": {
            "instrument": {
              "$ref": "#/$defs/InstrumentId"
            },
            "sample": {
              "$ref": "#/$defs/SampleId"
            },
            "type": {
              "const": "use_sample",
              "type": "string"
            }
          },
          "required": [
            "type",
            "instrument",
            "sample"
          ],
          "type": "object"
        },
        {
          "properties": {
            "instrument": {
              "$ref": "#/$defs/InstrumentId"
            },
            "mode": {
              "$ref": "#/$defs/SampleMode"
            },
            "type": {
              "const": "set_sample_mode",
              "type": "string"
            }
          },
          "required": [
            "type",
            "instrument",
            "mode"
          ],
          "type": "object"
        },
        {
          "properties": {
            "by": {
              "$ref": "#/$defs/SliceBy"
            },
            "gesture_id": {
              "anyOf": [
                {
                  "$ref": "#/$defs/GestureId"
                },
                {
                  "type": "null"
                }
              ],
              "default": null
            },
            "instrument": {
              "$ref": "#/$defs/InstrumentId"
            },
            "type": {
              "const": "slice_sample",
              "type": "string"
            }
          },
          "required": [
            "type",
            "instrument",
            "by"
          ],
          "type": "object"
        },
        {
          "properties": {
            "frame": {
              "format": "uint32",
              "minimum": 0,
              "type": "integer"
            },
            "gesture_id": {
              "anyOf": [
                {
                  "$ref": "#/$defs/GestureId"
                },
                {
                  "type": "null"
                }
              ],
              "default": null
            },
            "instrument": {
              "$ref": "#/$defs/InstrumentId"
            },
            "slice": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "snap": {
              "default": false,
              "type": "boolean"
            },
            "type": {
              "const": "move_slice",
              "type": "string"
            }
          },
          "required": [
            "type",
            "instrument",
            "slice",
            "frame"
          ],
          "type": "object"
        },
        {
          "properties": {
            "frame": {
              "format": "uint32",
              "minimum": 0,
              "type": "integer"
            },
            "instrument": {
              "$ref": "#/$defs/InstrumentId"
            },
            "snap": {
              "default": false,
              "type": "boolean"
            },
            "type": {
              "const": "add_slice",
              "type": "string"
            }
          },
          "required": [
            "type",
            "instrument",
            "frame"
          ],
          "type": "object"
        },
        {
          "properties": {
            "instrument": {
              "$ref": "#/$defs/InstrumentId"
            },
            "slice": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "remove_slice",
              "type": "string"
            }
          },
          "required": [
            "type",
            "instrument",
            "slice"
          ],
          "type": "object"
        },
        {
          "properties": {
            "instrument": {
              "$ref": "#/$defs/InstrumentId"
            },
            "reversed": {
              "type": "boolean"
            },
            "slice": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "reverse_slice",
              "type": "string"
            }
          },
          "required": [
            "type",
            "instrument",
            "slice",
            "reversed"
          ],
          "type": "object"
        },
        {
          "properties": {
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "slice_to_pattern",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track"
          ],
          "type": "object"
        },
        {
          "properties": {
            "sample": {
              "$ref": "#/$defs/SampleId"
            },
            "type": {
              "const": "remove_sample",
              "type": "string"
            }
          },
          "required": [
            "type",
            "sample"
          ],
          "type": "object"
        },
        {
          "properties": {
            "source": {
              "$ref": "#/$defs/ResampleSource"
            },
            "type": {
              "const": "start_resampling",
              "type": "string"
            }
          },
          "required": [
            "type",
            "source"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "stop_resampling",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "kit": {
              "type": "string"
            },
            "type": {
              "const": "add_kit",
              "type": "string"
            }
          },
          "required": [
            "type",
            "kit"
          ],
          "type": "object"
        },
        {
          "properties": {
            "hash": {
              "type": "string"
            },
            "type": {
              "const": "forget_sample",
              "type": "string"
            }
          },
          "required": [
            "type",
            "hash"
          ],
          "type": "object"
        },
        {
          "properties": {
            "pitch": {
              "$ref": "#/$defs/PitchClass"
            },
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "toggle_chord_tone",
              "type": "string"
            }
          },
          "required": [
            "type",
            "step",
            "pitch"
          ],
          "type": "object"
        },
        {
          "properties": {
            "bass": {
              "anyOf": [
                {
                  "$ref": "#/$defs/PitchClass"
                },
                {
                  "type": "null"
                }
              ]
            },
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "set_chord_bass",
              "type": "string"
            }
          },
          "required": [
            "type",
            "step"
          ],
          "type": "object"
        },
        {
          "properties": {
            "kit": {
              "type": "string"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "use_kit",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "kit"
          ],
          "type": "object"
        },
        {
          "properties": {
            "quality": {
              "$ref": "#/$defs/ChordQuality"
            },
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "set_chord_quality",
              "type": "string"
            }
          },
          "required": [
            "type",
            "step",
            "quality"
          ],
          "type": "object"
        },
        {
          "properties": {
            "row": {
              "$ref": "#/$defs/RowId"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "remove_kit_row",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "row"
          ],
          "type": "object"
        }
      ]
    },
    "AgentHelp": {
      "properties": {
        "allows": {
          "type": "string"
        },
        "asks": {
          "type": "string"
        },
        "failed": {
          "type": "string"
        }
      },
      "required": [
        "allows",
        "asks",
        "failed"
      ],
      "type": "object"
    },
    "Answer": {
      "enum": [
        "approved",
        "declined",
        "dropped"
      ],
      "type": "string"
    },
    "AppMessage": {
      "oneOf": [
        {
          "properties": {
            "call": {
              "$ref": "#/$defs/CallId"
            },
            "events": {
              "items": {
                "$ref": "#/$defs/Event"
              },
              "type": "array"
            },
            "turn": {
              "$ref": "#/$defs/TurnId"
            },
            "type": {
              "const": "acted",
              "type": "string"
            }
          },
          "required": [
            "type",
            "call",
            "turn",
            "events"
          ],
          "type": "object"
        },
        {
          "properties": {
            "call": {
              "$ref": "#/$defs/CallId"
            },
            "events": {
              "items": {
                "$ref": "#/$defs/Event"
              },
              "type": "array"
            },
            "type": {
              "const": "state",
              "type": "string"
            }
          },
          "required": [
            "type",
            "call",
            "events"
          ],
          "type": "object"
        },
        {
          "properties": {
            "events": {
              "items": {
                "$ref": "#/$defs/Event"
              },
              "type": "array"
            },
            "type": {
              "const": "news",
              "type": "string"
            }
          },
          "required": [
            "type",
            "events"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unreadable",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        }
      ]
    },
    "Approval": {
      "oneOf": [
        {
          "properties": {
            "type": {
              "const": "idle",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "action": {
              "$ref": "#/$defs/Action"
            },
            "description": {
              "type": "string"
            },
            "request": {
              "$ref": "#/$defs/RequestId"
            },
            "subject": {
              "type": [
                "string",
                "null"
              ]
            },
            "turn": {
              "$ref": "#/$defs/TurnId"
            },
            "type": {
              "const": "pending",
              "type": "string"
            }
          },
          "required": [
            "type",
            "request",
            "turn",
            "action",
            "description"
          ],
          "type": "object"
        },
        {
          "properties": {
            "answer": {
              "$ref": "#/$defs/Answer"
            },
            "request": {
              "$ref": "#/$defs/RequestId"
            },
            "turn": {
              "$ref": "#/$defs/TurnId"
            },
            "type": {
              "const": "answered",
              "type": "string"
            }
          },
          "required": [
            "type",
            "request",
            "turn",
            "answer"
          ],
          "type": "object"
        }
      ]
    },
    "BankSample": {
      "properties": {
        "bytes": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        },
        "channels": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "frames": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        },
        "hash": {
          "type": "string"
        },
        "instruments": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "name": {
          "type": "string"
        },
        "open": {
          "anyOf": [
            {
              "$ref": "#/$defs/SampleId"
            },
            {
              "type": "null"
            }
          ]
        },
        "songs": {
          "items": {
            "$ref": "#/$defs/BankUse"
          },
          "type": "array"
        }
      },
      "required": [
        "hash",
        "name",
        "frames",
        "channels",
        "bytes",
        "songs",
        "instruments"
      ],
      "type": "object"
    },
    "BankUse": {
      "properties": {
        "name": {
          "type": "string"
        },
        "song": {
          "$ref": "#/$defs/SongId"
        }
      },
      "required": [
        "song",
        "name"
      ],
      "type": "object"
    },
    "BankWords": {
      "additionalProperties": false,
      "properties": {
        "confirm": {
          "type": "string"
        },
        "delete": {
          "type": "string"
        },
        "forget_confirm": {
          "type": "string"
        },
        "hear_kit": {
          "type": "string"
        },
        "held": {
          "type": "string"
        },
        "held_unknown": {
          "type": "string"
        },
        "in_no_song": {
          "type": "string"
        },
        "in_songs": {
          "type": "string"
        },
        "keep": {
          "type": "string"
        },
        "kit": {
          "type": "string"
        },
        "kit_in_use": {
          "type": "string"
        },
        "kits": {
          "type": "string"
        },
        "megabytes": {
          "type": "string"
        },
        "remove": {
          "type": "string"
        },
        "remove_confirm": {
          "type": "string"
        },
        "seconds": {
          "type": "string"
        },
        "song": {
          "type": "string"
        },
        "take_kit": {
          "type": "string"
        },
        "tap_kit": {
          "type": "string"
        },
        "title": {
          "type": "string"
        },
        "use_kit": {
          "type": "string"
        },
        "use_kit_note": {
          "type": "string"
        }
      },
      "required": [
        "title",
        "held",
        "held_unknown",
        "song",
        "seconds",
        "megabytes",
        "in_songs",
        "in_no_song",
        "delete",
        "remove",
        "remove_confirm",
        "forget_confirm",
        "confirm",
        "keep",
        "kits",
        "take_kit",
        "use_kit",
        "use_kit_note",
        "hear_kit",
        "kit",
        "tap_kit",
        "kit_in_use"
      ],
      "type": "object"
    },
    "BoardWords": {
      "additionalProperties": false,
      "properties": {
        "guide": {
          "type": "string"
        },
        "remove": {
          "type": "string"
        },
        "split": {
          "type": "string"
        },
        "write": {
          "type": "string"
        },
        "write_all": {
          "type": "string"
        }
      },
      "required": [
        "guide",
        "write",
        "write_all",
        "split",
        "remove"
      ],
      "type": "object"
    },
    "BridgeMessage": {
      "oneOf": [
        {
          "properties": {
            "actions": {
              "items": {
                "$ref": "#/$defs/Action"
              },
              "type": "array"
            },
            "call": {
              "$ref": "#/$defs/CallId"
            },
            "type": {
              "const": "act",
              "type": "string"
            }
          },
          "required": [
            "type",
            "call",
            "actions"
          ],
          "type": "object"
        },
        {
          "properties": {
            "call": {
              "$ref": "#/$defs/CallId"
            },
            "type": {
              "const": "read_state",
              "type": "string"
            }
          },
          "required": [
            "type",
            "call"
          ],
          "type": "object"
        }
      ]
    },
    "Budget": {
      "properties": {
        "bank_bytes": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        },
        "bank_room": {
          "format": "uint32",
          "minimum": 0,
          "type": [
            "integer",
            "null"
          ]
        },
        "sample_most_frames": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        },
        "song_bytes": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        },
        "song_most_bytes": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        },
        "song_most_samples": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "song_samples": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        }
      },
      "required": [
        "bank_bytes",
        "song_bytes",
        "song_most_bytes",
        "song_samples",
        "song_most_samples",
        "sample_most_frames"
      ],
      "type": "object"
    },
    "BusView": {
      "properties": {
        "bus": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "eq": {
          "items": {
            "$ref": "#/$defs/ParamValue"
          },
          "type": "array"
        },
        "inserts": {
          "items": {
            "$ref": "#/$defs/FxView"
          },
          "type": "array"
        }
      },
      "required": [
        "bus",
        "inserts",
        "eq"
      ],
      "type": "object"
    },
    "CallId": {
      "format": "uint32",
      "minimum": 0,
      "type": "integer"
    },
    "Catalog": {
      "properties": {
        "agent": {
          "$ref": "#/$defs/AgentHelp"
        },
        "chord_words": {
          "$ref": "#/$defs/ChordWords"
        },
        "commands": {
          "items": {
            "$ref": "#/$defs/CommandOption"
          },
          "type": "array"
        },
        "conditions": {
          "items": {
            "$ref": "#/$defs/ConditionOption"
          },
          "type": "array"
        },
        "control_hints": {
          "$ref": "#/$defs/ControlHints"
        },
        "drum_loops": {
          "items": {
            "$ref": "#/$defs/LoopGroup"
          },
          "type": "array"
        },
        "envelope": {
          "$ref": "#/$defs/ModuleView"
        },
        "eq": {
          "$ref": "#/$defs/ModuleView"
        },
        "insert_slots": {
          "format": "uint",
          "minimum": 0,
          "type": "integer"
        },
        "kits": {
          "items": {
            "$ref": "#/$defs/KitView"
          },
          "type": "array"
        },
        "lfo": {
          "$ref": "#/$defs/ModuleView"
        },
        "load_near": {
          "format": "float",
          "type": "number"
        },
        "load_sheds_from": {
          "format": "float",
          "type": "number"
        },
        "loop_words": {
          "$ref": "#/$defs/LoopWords"
        },
        "meters": {
          "items": {
            "$ref": "#/$defs/Meter"
          },
          "type": "array"
        },
        "mix": {
          "$ref": "#/$defs/ModuleView"
        },
        "modules": {
          "items": {
            "$ref": "#/$defs/ModuleView"
          },
          "type": "array"
        },
        "offer_words": {
          "$ref": "#/$defs/OfferWords"
        },
        "presets": {
          "items": {
            "$ref": "#/$defs/PresetView"
          },
          "type": "array"
        },
        "purposes": {
          "items": {
            "$ref": "#/$defs/PurposeView"
          },
          "type": "array"
        },
        "roles": {
          "items": {
            "$ref": "#/$defs/RoleView"
          },
          "type": "array"
        },
        "sample_words": {
          "$ref": "#/$defs/SampleWords"
        },
        "scales": {
          "items": {
            "$ref": "#/$defs/ScaleView"
          },
          "type": "array"
        },
        "screen_words": {
          "$ref": "#/$defs/ScreenWords"
        },
        "shell": {
          "$ref": "#/$defs/ModuleView"
        },
        "slot_help": {
          "$ref": "#/$defs/SlotHelp"
        },
        "step": {
          "$ref": "#/$defs/ModuleView"
        },
        "step_help": {
          "$ref": "#/$defs/StepHelp"
        },
        "tempo_max_cbpm": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        },
        "tempo_min_cbpm": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        }
      },
      "required": [
        "modules",
        "shell",
        "mix",
        "eq",
        "lfo",
        "envelope",
        "step",
        "commands",
        "conditions",
        "step_help",
        "presets",
        "kits",
        "purposes",
        "drum_loops",
        "scales",
        "meters",
        "insert_slots",
        "load_near",
        "load_sheds_from",
        "slot_help",
        "control_hints",
        "tempo_min_cbpm",
        "tempo_max_cbpm",
        "agent",
        "offer_words",
        "loop_words",
        "sample_words",
        "roles",
        "chord_words",
        "screen_words"
      ],
      "type": "object"
    },
    "ChainAddress": {
      "oneOf": [
        {
          "properties": {
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "track",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track"
          ],
          "type": "object"
        },
        {
          "properties": {
            "bus": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "bus",
              "type": "string"
            }
          },
          "required": [
            "type",
            "bus"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "master",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        }
      ]
    },
    "Chip": {
      "properties": {
        "action": {
          "$ref": "#/$defs/Action"
        },
        "current": {
          "type": "boolean"
        },
        "detail": {
          "type": "string"
        },
        "name": {
          "type": "string"
        },
        "why": {
          "type": "string"
        }
      },
      "required": [
        "name",
        "detail",
        "why",
        "current",
        "action"
      ],
      "type": "object"
    },
    "ChordBass": {
      "properties": {
        "bass": {
          "$ref": "#/$defs/PitchClass"
        },
        "current": {
          "type": "boolean"
        },
        "name": {
          "type": "string"
        },
        "note": {
          "type": "string"
        },
        "word": {
          "type": "string"
        }
      },
      "required": [
        "bass",
        "note",
        "name",
        "word",
        "current"
      ],
      "type": "object"
    },
    "ChordColour": {
      "enum": [
        "plain",
        "seventh",
        "ninth",
        "sus2",
        "sus4",
        "third_in_bass",
        "fifth_in_bass"
      ],
      "type": "string"
    },
    "ChordColourWords": {
      "additionalProperties": false,
      "properties": {
        "fifth_in_bass": {
          "$ref": "#/$defs/ChordWord"
        },
        "ninth": {
          "$ref": "#/$defs/ChordWord"
        },
        "seventh": {
          "$ref": "#/$defs/ChordWord"
        },
        "sus2": {
          "$ref": "#/$defs/ChordWord"
        },
        "sus4": {
          "$ref": "#/$defs/ChordWord"
        },
        "third_in_bass": {
          "$ref": "#/$defs/ChordWord"
        }
      },
      "required": [
        "seventh",
        "ninth",
        "sus2",
        "sus4",
        "third_in_bass",
        "fifth_in_bass"
      ],
      "type": "object"
    },
    "ChordFunction": {
      "enum": [
        "home",
        "away",
        "tense"
      ],
      "type": "string"
    },
    "ChordFunctionWords": {
      "additionalProperties": false,
      "properties": {
        "away": {
          "$ref": "#/$defs/ChordWord"
        },
        "home": {
          "$ref": "#/$defs/ChordWord"
        },
        "tense": {
          "$ref": "#/$defs/ChordWord"
        }
      },
      "required": [
        "home",
        "away",
        "tense"
      ],
      "type": "object"
    },
    "ChordKind": {
      "properties": {
        "about": {
          "type": "string"
        },
        "current": {
          "type": "boolean"
        },
        "name": {
          "type": "string"
        },
        "quality": {
          "$ref": "#/$defs/ChordQuality"
        },
        "word": {
          "type": "string"
        }
      },
      "required": [
        "quality",
        "name",
        "word",
        "about",
        "current"
      ],
      "type": "object"
    },
    "ChordLaneWords": {
      "additionalProperties": false,
      "properties": {
        "numeral": {
          "type": "string"
        },
        "open": {
          "type": "string"
        }
      },
      "required": [
        "open",
        "numeral"
      ],
      "type": "object"
    },
    "ChordNotes": {
      "oneOf": [
        {
          "properties": {
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "one",
              "type": "string"
            }
          },
          "required": [
            "type",
            "step"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "all",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "offer": {
              "$ref": "#/$defs/OfferId"
            },
            "type": {
              "const": "offer",
              "type": "string"
            }
          },
          "required": [
            "type",
            "offer"
          ],
          "type": "object"
        }
      ]
    },
    "ChordOpening": {
      "properties": {
        "alternatives": {
          "items": {
            "$ref": "#/$defs/Chip"
          },
          "type": "array"
        },
        "end_tick": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        },
        "start_tick": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        },
        "step": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        }
      },
      "required": [
        "step",
        "start_tick",
        "end_tick",
        "alternatives"
      ],
      "type": "object"
    },
    "ChordPart": {
      "properties": {
        "high": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "low": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "rhythm": {
          "$ref": "#/$defs/ChordRhythm"
        },
        "spread": {
          "$ref": "#/$defs/ChordSpread"
        }
      },
      "required": [
        "rhythm",
        "spread",
        "low",
        "high"
      ],
      "type": "object"
    },
    "ChordPartWords": {
      "additionalProperties": false,
      "properties": {
        "close": {
          "type": "string"
        },
        "higher": {
          "type": "string"
        },
        "lower": {
          "type": "string"
        },
        "open": {
          "type": "string"
        },
        "register": {
          "$ref": "#/$defs/ChordWord"
        },
        "spread": {
          "$ref": "#/$defs/ChordWord"
        },
        "tab": {
          "type": "string"
        }
      },
      "required": [
        "tab",
        "register",
        "spread",
        "close",
        "open",
        "lower",
        "higher"
      ],
      "type": "object"
    },
    "ChordQuality": {
      "enum": [
        "major",
        "minor",
        "diminished",
        "augmented",
        "sus2",
        "sus4",
        "major7",
        "minor7",
        "dominant7",
        "half_diminished7",
        "diminished7",
        "major9",
        "minor9",
        "dominant9"
      ],
      "type": "string"
    },
    "ChordRhythm": {
      "enum": [
        "held"
      ],
      "type": "string"
    },
    "ChordSpread": {
      "enum": [
        "close",
        "open"
      ],
      "type": "string"
    },
    "ChordView": {
      "properties": {
        "alternatives": {
          "items": {
            "$ref": "#/$defs/Chip"
          },
          "type": "array"
        },
        "bass": {
          "anyOf": [
            {
              "$ref": "#/$defs/PitchClass"
            },
            {
              "type": "null"
            }
          ]
        },
        "cadence": {
          "anyOf": [
            {
              "$ref": "#/$defs/TermView"
            },
            {
              "type": "null"
            }
          ]
        },
        "end_tick": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        },
        "guide": {
          "items": {
            "$ref": "#/$defs/GuideRow"
          },
          "type": "array"
        },
        "inversions": {
          "items": {
            "$ref": "#/$defs/ChordBass"
          },
          "type": "array"
        },
        "kinds": {
          "items": {
            "$ref": "#/$defs/ChordKind"
          },
          "type": "array"
        },
        "motion": {
          "anyOf": [
            {
              "$ref": "#/$defs/TermView"
            },
            {
              "type": "null"
            }
          ]
        },
        "name": {
          "type": "string"
        },
        "numeral": {
          "type": "string"
        },
        "out": {
          "items": {
            "$ref": "#/$defs/OutNote"
          },
          "type": "array"
        },
        "pitches": {
          "items": {
            "format": "uint8",
            "maximum": 255,
            "minimum": 0,
            "type": "integer"
          },
          "type": "array"
        },
        "quality": {
          "$ref": "#/$defs/ChordQuality"
        },
        "root": {
          "$ref": "#/$defs/PitchClass"
        },
        "said": {
          "type": "string"
        },
        "shape": {
          "items": {
            "$ref": "#/$defs/ShapeTone"
          },
          "type": "array"
        },
        "start_tick": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        },
        "step": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "steps": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "tones": {
          "items": {
            "$ref": "#/$defs/PitchClass"
          },
          "type": "array"
        }
      },
      "required": [
        "step",
        "steps",
        "start_tick",
        "end_tick",
        "name",
        "root",
        "quality",
        "numeral",
        "tones",
        "guide",
        "out",
        "alternatives",
        "shape",
        "inversions",
        "said",
        "pitches",
        "kinds"
      ],
      "type": "object"
    },
    "ChordWord": {
      "additionalProperties": false,
      "properties": {
        "about": {
          "type": "string"
        },
        "word": {
          "type": "string"
        }
      },
      "required": [
        "word",
        "about"
      ],
      "type": "object"
    },
    "ChordWords": {
      "additionalProperties": false,
      "properties": {
        "board": {
          "$ref": "#/$defs/BoardWords"
        },
        "borrowed": {
          "$ref": "#/$defs/ChordWord"
        },
        "colours": {
          "$ref": "#/$defs/ChordColourWords"
        },
        "functions": {
          "$ref": "#/$defs/ChordFunctionWords"
        },
        "guide": {
          "$ref": "#/$defs/GuideWords"
        },
        "lane": {
          "$ref": "#/$defs/ChordLaneWords"
        },
        "part": {
          "$ref": "#/$defs/ChordPartWords"
        },
        "shaper": {
          "$ref": "#/$defs/ShaperWords"
        }
      },
      "required": [
        "guide",
        "board",
        "part",
        "functions",
        "borrowed",
        "colours",
        "lane",
        "shaper"
      ],
      "type": "object"
    },
    "ClipId": {
      "format": "uint16",
      "maximum": 65535,
      "minimum": 0,
      "type": "integer"
    },
    "ClipView": {
      "properties": {
        "clip": {
          "$ref": "#/$defs/ClipId"
        },
        "steps": {
          "items": {
            "$ref": "#/$defs/StepView"
          },
          "type": "array"
        }
      },
      "required": [
        "clip",
        "steps"
      ],
      "type": "object"
    },
    "CommandKind": {
      "enum": [
        "glide",
        "bend",
        "vibrato",
        "retrig",
        "arp"
      ],
      "type": "string"
    },
    "CommandOption": {
      "properties": {
        "kind": {
          "$ref": "#/$defs/CommandKind"
        },
        "module": {
          "$ref": "#/$defs/ModuleView"
        }
      },
      "required": [
        "kind",
        "module"
      ],
      "type": "object"
    },
    "CommandView": {
      "properties": {
        "kind": {
          "$ref": "#/$defs/CommandKind"
        },
        "params": {
          "items": {
            "$ref": "#/$defs/ParamValue"
          },
          "type": "array"
        }
      },
      "required": [
        "kind",
        "params"
      ],
      "type": "object"
    },
    "Condition": {
      "oneOf": [
        {
          "properties": {
            "type": {
              "const": "always",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "of": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "play": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "nth",
              "type": "string"
            }
          },
          "required": [
            "type",
            "play",
            "of"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "first",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "not_first",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "fill",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "not_fill",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        }
      ]
    },
    "ConditionOption": {
      "properties": {
        "condition": {
          "$ref": "#/$defs/Condition"
        },
        "text": {
          "type": "string"
        }
      },
      "required": [
        "condition",
        "text"
      ],
      "type": "object"
    },
    "ControlHints": {
      "additionalProperties": false,
      "properties": {
        "bar": {
          "type": "string"
        },
        "bars": {
          "type": "string"
        },
        "follow": {
          "type": "string"
        },
        "pattern": {
          "type": "string"
        },
        "tempo": {
          "type": "string"
        },
        "turn": {
          "type": "string"
        }
      },
      "required": [
        "turn",
        "tempo",
        "follow",
        "bar",
        "bars",
        "pattern"
      ],
      "type": "object"
    },
    "CutWays": {
      "properties": {
        "equal": {
          "$ref": "#/$defs/SliceBy"
        },
        "grid": {
          "$ref": "#/$defs/SliceBy"
        },
        "grid_steps": {
          "items": {
            "$ref": "#/$defs/GridStep"
          },
          "type": "array"
        },
        "hits": {
          "$ref": "#/$defs/SliceBy"
        },
        "part_counts": {
          "items": {
            "format": "uint8",
            "maximum": 255,
            "minimum": 0,
            "type": "integer"
          },
          "type": "array"
        },
        "whole": {
          "$ref": "#/$defs/SampleMode"
        }
      },
      "required": [
        "whole",
        "hits",
        "equal",
        "grid",
        "part_counts",
        "grid_steps"
      ],
      "type": "object"
    },
    "EffectsWords": {
      "additionalProperties": false,
      "properties": {
        "bus_out": {
          "type": "string"
        },
        "bypassed": {
          "type": "string"
        },
        "cost": {
          "type": "string"
        },
        "eq": {
          "type": "string"
        },
        "fader": {
          "type": "string"
        },
        "from_bus": {
          "type": "string"
        },
        "from_master": {
          "type": "string"
        },
        "from_track": {
          "type": "string"
        },
        "fully_wet": {
          "type": "string"
        },
        "heavy": {
          "type": "string"
        },
        "hot": {
          "type": "string"
        },
        "light": {
          "type": "string"
        },
        "limiter": {
          "type": "string"
        },
        "load": {
          "type": "string"
        },
        "load_about": {
          "type": "string"
        },
        "load_near": {
          "type": "string"
        },
        "load_unmeasured": {
          "type": "string"
        },
        "louder": {
          "type": "string"
        },
        "mark_hot": {
          "type": "string"
        },
        "mark_silent": {
          "type": "string"
        },
        "master_in": {
          "type": "string"
        },
        "medium": {
          "type": "string"
        },
        "named": {
          "type": "string"
        },
        "order": {
          "type": "string"
        },
        "places": {
          "items": {
            "type": "string"
          },
          "type": "array"
        },
        "quieter": {
          "type": "string"
        },
        "reorder": {
          "type": "string"
        },
        "row_send": {
          "type": "string"
        },
        "send": {
          "type": "string"
        },
        "shared": {
          "type": "string"
        },
        "silent": {
          "type": "string"
        },
        "source": {
          "type": "string"
        },
        "starved": {
          "type": "string"
        },
        "to_eq": {
          "type": "string"
        }
      },
      "required": [
        "named",
        "places",
        "order",
        "from_track",
        "from_bus",
        "from_master",
        "to_eq",
        "reorder",
        "bypassed",
        "quieter",
        "louder",
        "silent",
        "starved",
        "fully_wet",
        "hot",
        "mark_silent",
        "mark_hot",
        "source",
        "eq",
        "fader",
        "send",
        "row_send",
        "bus_out",
        "master_in",
        "limiter",
        "light",
        "medium",
        "heavy",
        "cost",
        "shared",
        "load",
        "load_about",
        "load_near",
        "load_unmeasured"
      ],
      "type": "object"
    },
    "Event": {
      "oneOf": [
        {
          "$ref": "#/$defs/Catalog",
          "properties": {
            "type": {
              "const": "catalog",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "$ref": "#/$defs/Profile",
          "properties": {
            "type": {
              "const": "profile",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "$ref": "#/$defs/SongList",
          "properties": {
            "type": {
              "const": "song_list",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "song": {
              "$ref": "#/$defs/SongId"
            },
            "type": {
              "const": "song_opened",
              "type": "string"
            }
          },
          "required": [
            "type",
            "song"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "song_closed",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "$ref": "#/$defs/ProjectMeta",
          "properties": {
            "type": {
              "const": "project_meta",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "$ref": "#/$defs/Pitches",
          "properties": {
            "type": {
              "const": "pitches",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "$ref": "#/$defs/PlaySurface",
          "properties": {
            "type": {
              "const": "play_surface",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "$ref": "#/$defs/Harmony",
          "properties": {
            "type": {
              "const": "harmony",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "$ref": "#/$defs/Song",
          "properties": {
            "type": {
              "const": "song",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "$ref": "#/$defs/PatternMeta",
          "properties": {
            "type": {
              "const": "pattern_meta",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "$ref": "#/$defs/ClipView",
          "properties": {
            "type": {
              "const": "clip",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "$ref": "#/$defs/InstrumentView",
          "properties": {
            "type": {
              "const": "instrument",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "$ref": "#/$defs/TrackMix",
          "properties": {
            "type": {
              "const": "track_mix",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "$ref": "#/$defs/BusView",
          "properties": {
            "type": {
              "const": "bus",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "$ref": "#/$defs/MasterView",
          "properties": {
            "type": {
              "const": "master",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "$ref": "#/$defs/Transport",
          "properties": {
            "type": {
              "const": "transport",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "$ref": "#/$defs/Rejected",
          "properties": {
            "type": {
              "const": "rejected",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "status": {
              "$ref": "#/$defs/ExportStatus"
            },
            "type": {
              "const": "export",
              "type": "string"
            }
          },
          "required": [
            "type",
            "status"
          ],
          "type": "object"
        },
        {
          "properties": {
            "approval": {
              "$ref": "#/$defs/Approval"
            },
            "type": {
              "const": "approval",
              "type": "string"
            }
          },
          "required": [
            "type",
            "approval"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "show",
              "type": "string"
            },
            "view": {
              "$ref": "#/$defs/View"
            }
          },
          "required": [
            "type",
            "view"
          ],
          "type": "object"
        },
        {
          "$ref": "#/$defs/Offers",
          "properties": {
            "type": {
              "const": "offers",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "$ref": "#/$defs/SampleList",
          "properties": {
            "type": {
              "const": "sample_meta",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "$ref": "#/$defs/SampleBank",
          "properties": {
            "type": {
              "const": "sample_bank",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        }
      ]
    },
    "ExportStatus": {
      "oneOf": [
        {
          "properties": {
            "type": {
              "const": "idle",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "percent": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "ringing": {
              "type": "boolean"
            },
            "song": {
              "$ref": "#/$defs/SongId"
            },
            "type": {
              "const": "rendering",
              "type": "string"
            }
          },
          "required": [
            "type",
            "song",
            "percent",
            "ringing"
          ],
          "type": "object"
        }
      ]
    },
    "Fill": {
      "enum": [
        "released",
        "held"
      ],
      "type": "string"
    },
    "FxView": {
      "properties": {
        "available": {
          "type": "boolean"
        },
        "bypass": {
          "type": "boolean"
        },
        "module": {
          "type": "string"
        },
        "params": {
          "items": {
            "$ref": "#/$defs/ParamValue"
          },
          "type": "array"
        },
        "preset": {
          "anyOf": [
            {
              "$ref": "#/$defs/PresetId"
            },
            {
              "type": "null"
            }
          ]
        },
        "sidechain": {
          "anyOf": [
            {
              "$ref": "#/$defs/TrackId"
            },
            {
              "type": "null"
            }
          ]
        },
        "wet": {
          "format": "float",
          "type": "number"
        }
      },
      "required": [
        "module",
        "available",
        "bypass",
        "wet",
        "params"
      ],
      "type": "object"
    },
    "GestureId": {
      "format": "uint32",
      "minimum": 0,
      "type": "integer"
    },
    "GridStep": {
      "properties": {
        "name": {
          "type": "string"
        },
        "step": {
          "$ref": "#/$defs/StepDiv"
        }
      },
      "required": [
        "step",
        "name"
      ],
      "type": "object"
    },
    "GuideLevel": {
      "enum": [
        "root",
        "tone",
        "scale",
        "outside"
      ],
      "type": "string"
    },
    "GuideMemberWords": {
      "additionalProperties": false,
      "properties": {
        "fifth": {
          "type": "string"
        },
        "fourth": {
          "type": "string"
        },
        "ninth": {
          "type": "string"
        },
        "root": {
          "type": "string"
        },
        "second": {
          "type": "string"
        },
        "seventh": {
          "type": "string"
        },
        "sixth": {
          "type": "string"
        },
        "third": {
          "type": "string"
        }
      },
      "required": [
        "root",
        "second",
        "third",
        "fourth",
        "fifth",
        "sixth",
        "seventh",
        "ninth"
      ],
      "type": "object"
    },
    "GuideRow": {
      "properties": {
        "class": {
          "$ref": "#/$defs/PitchClass"
        },
        "level": {
          "$ref": "#/$defs/GuideLevel"
        },
        "words": {
          "type": "string"
        }
      },
      "required": [
        "class",
        "level",
        "words"
      ],
      "type": "object"
    },
    "GuideWords": {
      "additionalProperties": false,
      "properties": {
        "bass": {
          "type": "string"
        },
        "member": {
          "type": "string"
        },
        "members": {
          "$ref": "#/$defs/GuideMemberWords"
        },
        "root": {
          "type": "string"
        },
        "scale": {
          "type": "string"
        }
      },
      "required": [
        "root",
        "member",
        "bass",
        "scale",
        "members"
      ],
      "type": "object"
    },
    "Harmony": {
      "properties": {
        "chords": {
          "items": {
            "$ref": "#/$defs/ChordView"
          },
          "type": "array"
        },
        "notes": {
          "items": {
            "$ref": "#/$defs/NoteRoleView"
          },
          "type": "array"
        },
        "openings": {
          "items": {
            "$ref": "#/$defs/ChordOpening"
          },
          "type": "array"
        },
        "palette": {
          "$ref": "#/$defs/Palette"
        },
        "pattern": {
          "$ref": "#/$defs/PatternId"
        }
      },
      "required": [
        "pattern",
        "chords",
        "openings",
        "notes",
        "palette"
      ],
      "type": "object"
    },
    "HelpText": {
      "properties": {
        "listen": {
          "type": "string"
        },
        "what": {
          "type": "string"
        },
        "when": {
          "type": "string"
        }
      },
      "required": [
        "what",
        "listen",
        "when"
      ],
      "type": "object"
    },
    "HereWords": {
      "additionalProperties": false,
      "properties": {
        "chord_board": {
          "type": "string"
        },
        "chords_track": {
          "type": "string"
        },
        "effects": {
          "type": "string"
        },
        "ideas": {
          "type": "string"
        },
        "kit_editor": {
          "type": "string"
        },
        "overview": {
          "type": "string"
        },
        "pitch_editor": {
          "type": "string"
        },
        "sampler": {
          "type": "string"
        },
        "section": {
          "type": "string"
        },
        "synth": {
          "type": "string"
        }
      },
      "required": [
        "overview",
        "kit_editor",
        "pitch_editor",
        "chords_track",
        "chord_board",
        "section",
        "ideas",
        "synth",
        "sampler",
        "effects"
      ],
      "type": "object"
    },
    "HitChange": {
      "enum": [
        "added",
        "added_for_fills",
        "removed"
      ],
      "type": "string"
    },
    "InsertAt": {
      "properties": {
        "chain": {
          "$ref": "#/$defs/ChainAddress"
        },
        "slot": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        }
      },
      "required": [
        "chain",
        "slot"
      ],
      "type": "object"
    },
    "InstrumentId": {
      "format": "uint16",
      "maximum": 65535,
      "minimum": 0,
      "type": "integer"
    },
    "InstrumentView": {
      "properties": {
        "available": {
          "type": "boolean"
        },
        "instrument": {
          "$ref": "#/$defs/InstrumentId"
        },
        "module": {
          "type": "string"
        },
        "name": {
          "type": "string"
        },
        "named_after": {
          "anyOf": [
            {
              "$ref": "#/$defs/PresetId"
            },
            {
              "type": "null"
            }
          ]
        },
        "preset": {
          "anyOf": [
            {
              "$ref": "#/$defs/PresetId"
            },
            {
              "type": "null"
            }
          ]
        },
        "sample": {
          "anyOf": [
            {
              "$ref": "#/$defs/SampleUseView"
            },
            {
              "type": "null"
            }
          ]
        },
        "shell": {
          "items": {
            "$ref": "#/$defs/ParamValue"
          },
          "type": "array"
        },
        "slots": {
          "items": {
            "anyOf": [
              {
                "$ref": "#/$defs/SlotView"
              },
              {
                "type": "null"
              }
            ]
          },
          "type": "array"
        },
        "source": {
          "items": {
            "$ref": "#/$defs/ParamValue"
          },
          "type": "array"
        }
      },
      "required": [
        "instrument",
        "name",
        "module",
        "available",
        "source",
        "shell",
        "slots"
      ],
      "type": "object"
    },
    "Key": {
      "properties": {
        "scale": {
          "$ref": "#/$defs/ScaleId"
        },
        "tonic": {
          "$ref": "#/$defs/PitchClass"
        }
      },
      "required": [
        "tonic",
        "scale"
      ],
      "type": "object"
    },
    "KitRowView": {
      "properties": {
        "choke_group": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": [
            "integer",
            "null"
          ]
        },
        "instrument": {
          "$ref": "#/$defs/InstrumentId"
        },
        "mix": {
          "items": {
            "$ref": "#/$defs/ParamValue"
          },
          "type": "array"
        },
        "name": {
          "type": "string"
        },
        "pitch": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        }
      },
      "required": [
        "name",
        "instrument",
        "pitch",
        "mix"
      ],
      "type": "object"
    },
    "KitSound": {
      "properties": {
        "name": {
          "type": "string"
        },
        "purpose": {
          "$ref": "#/$defs/Purpose"
        }
      },
      "required": [
        "name",
        "purpose"
      ],
      "type": "object"
    },
    "KitView": {
      "properties": {
        "about": {
          "type": "string"
        },
        "kit": {
          "type": "string"
        },
        "name": {
          "type": "string"
        },
        "rows": {
          "items": {
            "$ref": "#/$defs/KitSound"
          },
          "type": "array"
        }
      },
      "required": [
        "kit",
        "name",
        "about",
        "rows"
      ],
      "type": "object"
    },
    "Limit": {
      "enum": [
        "songs",
        "tracks",
        "instruments",
        "clips",
        "patterns",
        "song_rows",
        "notes",
        "locks",
        "commands",
        "inserts",
        "file_size",
        "samples",
        "sample_memory",
        "sample_length",
        "slices"
      ],
      "type": "string"
    },
    "Line": {
      "enum": [
        "bass",
        "lead"
      ],
      "type": "string"
    },
    "Lock": {
      "properties": {
        "mode": {
          "$ref": "#/$defs/LockMode"
        },
        "param": {
          "$ref": "#/$defs/ParamId"
        },
        "ramp": {
          "type": "boolean"
        },
        "random": {
          "format": "float",
          "type": "number"
        },
        "target": {
          "$ref": "#/$defs/ParamTarget"
        },
        "value": {
          "format": "float",
          "type": "number"
        }
      },
      "required": [
        "target",
        "param",
        "value",
        "mode",
        "ramp",
        "random"
      ],
      "type": "object"
    },
    "LockMode": {
      "enum": [
        "absolute",
        "relative"
      ],
      "type": "string"
    },
    "LockView": {
      "properties": {
        "lock": {
          "$ref": "#/$defs/Lock"
        },
        "module": {
          "type": "string"
        },
        "name": {
          "type": "string"
        },
        "owner": {
          "type": "string"
        },
        "shown": {
          "format": "float",
          "type": "number"
        }
      },
      "required": [
        "lock",
        "shown",
        "name",
        "owner",
        "module"
      ],
      "type": "object"
    },
    "LoopGroup": {
      "properties": {
        "genre": {
          "type": "string"
        },
        "loops": {
          "items": {
            "$ref": "#/$defs/LoopView"
          },
          "type": "array"
        }
      },
      "required": [
        "genre",
        "loops"
      ],
      "type": "object"
    },
    "LoopMenuWords": {
      "additionalProperties": false,
      "properties": {
        "all": {
          "type": "string"
        },
        "genres": {
          "type": "string"
        }
      },
      "required": [
        "genres",
        "all"
      ],
      "type": "object"
    },
    "LoopStep": {
      "properties": {
        "step": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "velocity": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        }
      },
      "required": [
        "step",
        "velocity"
      ],
      "type": "object"
    },
    "LoopView": {
      "properties": {
        "kind": {
          "type": "string"
        },
        "lanes": {
          "items": {
            "items": {
              "$ref": "#/$defs/LoopStep"
            },
            "type": "array"
          },
          "type": "array"
        },
        "meter": {
          "$ref": "#/$defs/Meter"
        },
        "meter_words": {
          "type": [
            "string",
            "null"
          ]
        },
        "name": {
          "type": "string"
        },
        "steps": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "template": {
          "$ref": "#/$defs/TemplateId"
        },
        "why": {
          "type": "string"
        }
      },
      "required": [
        "template",
        "name",
        "kind",
        "why",
        "meter",
        "steps",
        "lanes"
      ],
      "type": "object"
    },
    "LoopWords": {
      "properties": {
        "elsewhere": {
          "type": "string"
        },
        "replaced": {
          "type": "string"
        },
        "replaces": {
          "type": "string"
        }
      },
      "required": [
        "elsewhere",
        "replaces",
        "replaced"
      ],
      "type": "object"
    },
    "MasterView": {
      "properties": {
        "eq": {
          "items": {
            "$ref": "#/$defs/ParamValue"
          },
          "type": "array"
        },
        "inserts": {
          "items": {
            "$ref": "#/$defs/FxView"
          },
          "type": "array"
        }
      },
      "required": [
        "inserts",
        "eq"
      ],
      "type": "object"
    },
    "Meter": {
      "properties": {
        "denominator": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "grouping": {
          "items": {
            "format": "uint8",
            "maximum": 255,
            "minimum": 0,
            "type": "integer"
          },
          "type": "array"
        },
        "numerator": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        }
      },
      "required": [
        "numerator",
        "denominator",
        "grouping"
      ],
      "type": "object"
    },
    "MidiKey": {
      "properties": {
        "note": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "pitch": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "row": {
          "$ref": "#/$defs/RowId"
        }
      },
      "required": [
        "note",
        "row",
        "pitch"
      ],
      "type": "object"
    },
    "ModKind": {
      "enum": [
        "lfo",
        "envelope"
      ],
      "type": "string"
    },
    "ModTarget": {
      "oneOf": [
        {
          "properties": {
            "param": {
              "$ref": "#/$defs/ParamId"
            },
            "type": {
              "const": "source",
              "type": "string"
            }
          },
          "required": [
            "type",
            "param"
          ],
          "type": "object"
        },
        {
          "properties": {
            "param": {
              "$ref": "#/$defs/ParamId"
            },
            "type": {
              "const": "shell",
              "type": "string"
            }
          },
          "required": [
            "type",
            "param"
          ],
          "type": "object"
        },
        {
          "properties": {
            "param": {
              "$ref": "#/$defs/ParamId"
            },
            "slot": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "slot",
              "type": "string"
            }
          },
          "required": [
            "type",
            "slot",
            "param"
          ],
          "type": "object"
        }
      ]
    },
    "ModuleCost": {
      "enum": [
        "light",
        "medium",
        "heavy"
      ],
      "type": "string"
    },
    "ModuleKind": {
      "enum": [
        "source",
        "effect"
      ],
      "type": "string"
    },
    "ModuleView": {
      "properties": {
        "cost": {
          "$ref": "#/$defs/ModuleCost"
        },
        "help": {
          "anyOf": [
            {
              "$ref": "#/$defs/HelpText"
            },
            {
              "type": "null"
            }
          ]
        },
        "id": {
          "type": "string"
        },
        "kind": {
          "$ref": "#/$defs/ModuleKind"
        },
        "name": {
          "type": "string"
        },
        "one_shot": {
          "type": "boolean"
        },
        "pages": {
          "items": {
            "$ref": "#/$defs/PageView"
          },
          "type": "array"
        },
        "params": {
          "items": {
            "$ref": "#/$defs/ParamView"
          },
          "type": "array"
        },
        "sidechain": {
          "type": "boolean"
        },
        "teaches": {
          "type": "string"
        }
      },
      "required": [
        "id",
        "name",
        "kind",
        "teaches",
        "one_shot",
        "sidechain",
        "cost",
        "pages",
        "params"
      ],
      "type": "object"
    },
    "NoteRange": {
      "properties": {
        "high": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "low": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        }
      },
      "required": [
        "low",
        "high"
      ],
      "type": "object"
    },
    "NoteRoleView": {
      "properties": {
        "kind": {
          "$ref": "#/$defs/RoleKind"
        },
        "name": {
          "type": "string"
        },
        "pitch": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "step": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "text": {
          "type": "string"
        },
        "track": {
          "$ref": "#/$defs/TrackId"
        }
      },
      "required": [
        "track",
        "step",
        "pitch",
        "kind",
        "name",
        "text"
      ],
      "type": "object"
    },
    "NoteView": {
      "properties": {
        "gate_steps": {
          "format": "float",
          "type": "number"
        },
        "gate_ticks": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        },
        "level": {
          "format": "float",
          "type": "number"
        },
        "offset_ticks": {
          "format": "int16",
          "maximum": 32767,
          "minimum": -32768,
          "type": "integer"
        },
        "pitch": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "velocity": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        }
      },
      "required": [
        "pitch",
        "velocity",
        "level",
        "gate_ticks",
        "gate_steps",
        "offset_ticks"
      ],
      "type": "object"
    },
    "OfferChord": {
      "properties": {
        "guide": {
          "items": {
            "$ref": "#/$defs/GuideRow"
          },
          "type": "array"
        },
        "name": {
          "type": "string"
        },
        "pad": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": [
            "integer",
            "null"
          ]
        },
        "step": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        }
      },
      "required": [
        "step",
        "name",
        "guide"
      ],
      "type": "object"
    },
    "OfferHit": {
      "properties": {
        "change": {
          "$ref": "#/$defs/HitChange"
        },
        "row": {
          "$ref": "#/$defs/RowId"
        },
        "step": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "velocity": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        }
      },
      "required": [
        "row",
        "step",
        "velocity",
        "change"
      ],
      "type": "object"
    },
    "OfferId": {
      "format": "uint32",
      "minimum": 0,
      "type": "integer"
    },
    "OfferLane": {
      "properties": {
        "crowded": {
          "type": "boolean"
        },
        "offers": {
          "items": {
            "$ref": "#/$defs/OfferView"
          },
          "type": "array"
        },
        "place": {
          "$ref": "#/$defs/OfferPlace"
        }
      },
      "required": [
        "place",
        "offers",
        "crowded"
      ],
      "type": "object"
    },
    "OfferNote": {
      "properties": {
        "gate_ticks": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        },
        "pitch": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "step": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "velocity": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        }
      },
      "required": [
        "step",
        "pitch",
        "velocity",
        "gate_ticks"
      ],
      "type": "object"
    },
    "OfferPlace": {
      "oneOf": [
        {
          "properties": {
            "type": {
              "const": "chords",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "scale",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "bass",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track"
          ],
          "type": "object"
        },
        {
          "properties": {
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "melody",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track"
          ],
          "type": "object"
        },
        {
          "properties": {
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "drums",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track"
          ],
          "type": "object"
        }
      ]
    },
    "OfferView": {
      "properties": {
        "action": {
          "$ref": "#/$defs/Action"
        },
        "offer": {
          "$ref": "#/$defs/OfferId"
        },
        "plain": {
          "type": "string"
        },
        "reason": {
          "type": "string"
        },
        "spice": {
          "$ref": "#/$defs/Spice"
        },
        "summary": {
          "type": "string"
        },
        "technique": {
          "type": "string"
        },
        "writes": {
          "$ref": "#/$defs/OfferWrites"
        }
      },
      "required": [
        "offer",
        "technique",
        "plain",
        "spice",
        "reason",
        "summary",
        "writes",
        "action"
      ],
      "type": "object"
    },
    "OfferWords": {
      "additionalProperties": false,
      "properties": {
        "crowded": {
          "type": "string"
        },
        "fills": {
          "type": "string"
        },
        "keep": {
          "type": "string"
        },
        "more": {
          "type": "string"
        },
        "open": {
          "$ref": "#/$defs/PlaceWords"
        },
        "spice": {
          "$ref": "#/$defs/SpiceWords"
        },
        "taken": {
          "type": "string"
        },
        "titles": {
          "$ref": "#/$defs/PlaceWords"
        },
        "waiting": {
          "$ref": "#/$defs/PlaceWords"
        }
      },
      "required": [
        "spice",
        "open",
        "titles",
        "waiting",
        "more",
        "keep",
        "taken",
        "fills",
        "crowded"
      ],
      "type": "object"
    },
    "OfferWrites": {
      "oneOf": [
        {
          "properties": {
            "bars": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "chords": {
              "items": {
                "$ref": "#/$defs/OfferChord"
              },
              "type": "array"
            },
            "type": {
              "const": "chords",
              "type": "string"
            }
          },
          "required": [
            "type",
            "chords",
            "bars"
          ],
          "type": "object"
        },
        {
          "properties": {
            "notes": {
              "items": {
                "$ref": "#/$defs/OfferNote"
              },
              "type": "array"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "notes",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "notes"
          ],
          "type": "object"
        },
        {
          "properties": {
            "key": {
              "$ref": "#/$defs/Key"
            },
            "name": {
              "type": "string"
            },
            "type": {
              "const": "key",
              "type": "string"
            }
          },
          "required": [
            "type",
            "key",
            "name"
          ],
          "type": "object"
        },
        {
          "properties": {
            "hits": {
              "items": {
                "$ref": "#/$defs/OfferHit"
              },
              "type": "array"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "hits",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "hits"
          ],
          "type": "object"
        }
      ]
    },
    "Offers": {
      "properties": {
        "lanes": {
          "items": {
            "$ref": "#/$defs/OfferLane"
          },
          "type": "array"
        },
        "pattern": {
          "$ref": "#/$defs/PatternId"
        }
      },
      "required": [
        "pattern",
        "lanes"
      ],
      "type": "object"
    },
    "OutNote": {
      "properties": {
        "pitch": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "step": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "track": {
          "$ref": "#/$defs/TrackId"
        }
      },
      "required": [
        "track",
        "step",
        "pitch"
      ],
      "type": "object"
    },
    "PadBank": {
      "properties": {
        "banks": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "can_back": {
          "type": "boolean"
        },
        "can_forward": {
          "type": "boolean"
        },
        "first": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "last": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "number": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        }
      },
      "required": [
        "number",
        "banks",
        "first",
        "last",
        "can_back",
        "can_forward"
      ],
      "type": "object"
    },
    "PadView": {
      "properties": {
        "in_scale": {
          "type": "boolean"
        },
        "name": {
          "type": "string"
        },
        "pitch": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "row": {
          "$ref": "#/$defs/RowId"
        },
        "slice": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": [
            "integer",
            "null"
          ]
        },
        "tonic": {
          "type": "boolean"
        },
        "velocity": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        }
      },
      "required": [
        "row",
        "pitch",
        "velocity",
        "name",
        "in_scale",
        "tonic"
      ],
      "type": "object"
    },
    "PageOwner": {
      "enum": [
        "module",
        "shell"
      ],
      "type": "string"
    },
    "PageView": {
      "properties": {
        "name": {
          "type": "string"
        },
        "owner": {
          "$ref": "#/$defs/PageOwner"
        },
        "params": {
          "items": {
            "$ref": "#/$defs/ParamId"
          },
          "type": "array"
        },
        "part": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "parts": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        }
      },
      "required": [
        "name",
        "owner",
        "params",
        "part",
        "parts"
      ],
      "type": "object"
    },
    "Palette": {
      "properties": {
        "pads": {
          "items": {
            "$ref": "#/$defs/PalettePad"
          },
          "type": "array"
        },
        "track": {
          "anyOf": [
            {
              "$ref": "#/$defs/TrackId"
            },
            {
              "type": "null"
            }
          ]
        }
      },
      "required": [
        "pads"
      ],
      "type": "object"
    },
    "PaletteChord": {
      "properties": {
        "bass": {
          "anyOf": [
            {
              "$ref": "#/$defs/PitchClass"
            },
            {
              "type": "null"
            }
          ]
        },
        "colour": {
          "$ref": "#/$defs/ChordColour"
        },
        "name": {
          "type": "string"
        },
        "numeral": {
          "type": "string"
        },
        "pitches": {
          "items": {
            "format": "uint8",
            "maximum": 255,
            "minimum": 0,
            "type": "integer"
          },
          "type": "array"
        },
        "quality": {
          "$ref": "#/$defs/ChordQuality"
        },
        "root": {
          "$ref": "#/$defs/PitchClass"
        }
      },
      "required": [
        "name",
        "colour",
        "root",
        "quality",
        "numeral",
        "pitches"
      ],
      "type": "object"
    },
    "PalettePad": {
      "properties": {
        "borrowed": {
          "type": "boolean"
        },
        "chord": {
          "$ref": "#/$defs/PaletteChord"
        },
        "colours": {
          "items": {
            "$ref": "#/$defs/PaletteChord"
          },
          "type": "array"
        },
        "function": {
          "$ref": "#/$defs/ChordFunction"
        }
      },
      "required": [
        "chord",
        "function",
        "borrowed",
        "colours"
      ],
      "type": "object"
    },
    "ParamAddress": {
      "oneOf": [
        {
          "properties": {
            "instrument": {
              "$ref": "#/$defs/InstrumentId"
            },
            "param": {
              "$ref": "#/$defs/ParamId"
            },
            "type": {
              "const": "instrument_source",
              "type": "string"
            }
          },
          "required": [
            "type",
            "instrument",
            "param"
          ],
          "type": "object"
        },
        {
          "properties": {
            "instrument": {
              "$ref": "#/$defs/InstrumentId"
            },
            "param": {
              "$ref": "#/$defs/ParamId"
            },
            "type": {
              "const": "instrument_shell",
              "type": "string"
            }
          },
          "required": [
            "type",
            "instrument",
            "param"
          ],
          "type": "object"
        },
        {
          "properties": {
            "param": {
              "$ref": "#/$defs/ParamId"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "track_mix",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "param"
          ],
          "type": "object"
        },
        {
          "properties": {
            "param": {
              "$ref": "#/$defs/ParamId"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "track_eq",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "param"
          ],
          "type": "object"
        },
        {
          "properties": {
            "param": {
              "$ref": "#/$defs/ParamId"
            },
            "slot": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "track_insert",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "slot",
            "param"
          ],
          "type": "object"
        },
        {
          "properties": {
            "param": {
              "$ref": "#/$defs/ParamId"
            },
            "row": {
              "$ref": "#/$defs/RowId"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "kit_row_mix",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "row",
            "param"
          ],
          "type": "object"
        },
        {
          "properties": {
            "bus": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "param": {
              "$ref": "#/$defs/ParamId"
            },
            "type": {
              "const": "bus_eq",
              "type": "string"
            }
          },
          "required": [
            "type",
            "bus",
            "param"
          ],
          "type": "object"
        },
        {
          "properties": {
            "bus": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "param": {
              "$ref": "#/$defs/ParamId"
            },
            "slot": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "bus_insert",
              "type": "string"
            }
          },
          "required": [
            "type",
            "bus",
            "slot",
            "param"
          ],
          "type": "object"
        },
        {
          "properties": {
            "param": {
              "$ref": "#/$defs/ParamId"
            },
            "type": {
              "const": "master_eq",
              "type": "string"
            }
          },
          "required": [
            "type",
            "param"
          ],
          "type": "object"
        },
        {
          "properties": {
            "param": {
              "$ref": "#/$defs/ParamId"
            },
            "slot": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "master_insert",
              "type": "string"
            }
          },
          "required": [
            "type",
            "slot",
            "param"
          ],
          "type": "object"
        },
        {
          "properties": {
            "instrument": {
              "$ref": "#/$defs/InstrumentId"
            },
            "param": {
              "$ref": "#/$defs/ParamId"
            },
            "slot": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "instrument_slot",
              "type": "string"
            }
          },
          "required": [
            "type",
            "instrument",
            "slot",
            "param"
          ],
          "type": "object"
        }
      ]
    },
    "ParamCurve": {
      "enum": [
        "linear",
        "exponential"
      ],
      "type": "string"
    },
    "ParamId": {
      "format": "uint16",
      "maximum": 65535,
      "minimum": 0,
      "type": "integer"
    },
    "ParamTarget": {
      "oneOf": [
        {
          "properties": {
            "type": {
              "const": "source",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "shell",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "slot": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "mod_slot",
              "type": "string"
            }
          },
          "required": [
            "type",
            "slot"
          ],
          "type": "object"
        },
        {
          "properties": {
            "slot": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "insert",
              "type": "string"
            }
          },
          "required": [
            "type",
            "slot"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "track_mix",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "track_eq",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "bus": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "slot": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "bus_insert",
              "type": "string"
            }
          },
          "required": [
            "type",
            "bus",
            "slot"
          ],
          "type": "object"
        },
        {
          "properties": {
            "slot": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "master_insert",
              "type": "string"
            }
          },
          "required": [
            "type",
            "slot"
          ],
          "type": "object"
        }
      ]
    },
    "ParamUnit": {
      "enum": [
        "none",
        "percent",
        "hertz",
        "seconds",
        "decibels",
        "semitones"
      ],
      "type": "string"
    },
    "ParamValue": {
      "properties": {
        "param": {
          "$ref": "#/$defs/ParamId"
        },
        "value": {
          "format": "float",
          "type": "number"
        }
      },
      "required": [
        "param",
        "value"
      ],
      "type": "object"
    },
    "ParamView": {
      "properties": {
        "curve": {
          "$ref": "#/$defs/ParamCurve"
        },
        "default": {
          "format": "float",
          "type": "number"
        },
        "help": {
          "$ref": "#/$defs/HelpText"
        },
        "labels": {
          "items": {
            "type": "string"
          },
          "type": "array"
        },
        "main": {
          "type": "boolean"
        },
        "max": {
          "format": "float",
          "type": "number"
        },
        "min": {
          "format": "float",
          "type": "number"
        },
        "name": {
          "type": "string"
        },
        "param": {
          "$ref": "#/$defs/ParamId"
        },
        "steps": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": [
            "integer",
            "null"
          ]
        },
        "unit": {
          "$ref": "#/$defs/ParamUnit"
        },
        "visual": {
          "$ref": "#/$defs/ParamVisual"
        }
      },
      "required": [
        "param",
        "name",
        "unit",
        "min",
        "max",
        "curve",
        "default",
        "labels",
        "main",
        "visual",
        "help"
      ],
      "type": "object"
    },
    "ParamVisual": {
      "enum": [
        "envelope",
        "response",
        "waveform",
        "modulation",
        "level"
      ],
      "type": "string"
    },
    "PatternId": {
      "format": "uint16",
      "maximum": 65535,
      "minimum": 0,
      "type": "integer"
    },
    "PatternMeta": {
      "properties": {
        "bar_ticks": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        },
        "bars": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "grids": {
          "items": {
            "$ref": "#/$defs/TrackGrid"
          },
          "type": "array"
        },
        "length_ticks": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        },
        "meter": {
          "$ref": "#/$defs/Meter"
        },
        "name": {
          "type": "string"
        },
        "pattern": {
          "$ref": "#/$defs/PatternId"
        },
        "swing": {
          "$ref": "#/$defs/Swing"
        },
        "swing_max_ticks": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "swing_percent": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        }
      },
      "required": [
        "pattern",
        "name",
        "meter",
        "bars",
        "bar_ticks",
        "length_ticks",
        "swing",
        "swing_max_ticks",
        "swing_percent",
        "grids"
      ],
      "type": "object"
    },
    "PitchClass": {
      "enum": [
        "c",
        "cs",
        "d",
        "ds",
        "e",
        "f",
        "fs",
        "g",
        "gs",
        "a",
        "as",
        "b"
      ],
      "type": "string"
    },
    "PitchClassView": {
      "properties": {
        "class": {
          "$ref": "#/$defs/PitchClass"
        },
        "name": {
          "type": "string"
        }
      },
      "required": [
        "class",
        "name"
      ],
      "type": "object"
    },
    "PitchView": {
      "properties": {
        "class": {
          "$ref": "#/$defs/PitchClass"
        },
        "in_scale": {
          "type": "boolean"
        },
        "name": {
          "type": "string"
        },
        "offered": {
          "type": "boolean"
        },
        "tonic": {
          "type": "boolean"
        }
      },
      "required": [
        "name",
        "class",
        "in_scale",
        "tonic",
        "offered"
      ],
      "type": "object"
    },
    "PitchWindowWords": {
      "additionalProperties": false,
      "properties": {
        "higher": {
          "type": "string"
        },
        "higher_about": {
          "type": "string"
        },
        "lower": {
          "type": "string"
        },
        "lower_about": {
          "type": "string"
        },
        "notes_above": {
          "type": "string"
        },
        "notes_below": {
          "type": "string"
        },
        "range": {
          "type": "string"
        },
        "range_about": {
          "type": "string"
        },
        "shown": {
          "type": "string"
        }
      },
      "required": [
        "higher",
        "lower",
        "higher_about",
        "lower_about",
        "notes_above",
        "notes_below",
        "range",
        "range_about",
        "shown"
      ],
      "type": "object"
    },
    "Pitches": {
      "properties": {
        "classes": {
          "items": {
            "$ref": "#/$defs/PitchClassView"
          },
          "type": "array"
        },
        "pitches": {
          "items": {
            "$ref": "#/$defs/PitchView"
          },
          "type": "array"
        }
      },
      "required": [
        "pitches",
        "classes"
      ],
      "type": "object"
    },
    "PlaceWords": {
      "additionalProperties": false,
      "properties": {
        "bass": {
          "type": "string"
        },
        "chords": {
          "type": "string"
        },
        "drums": {
          "type": "string"
        },
        "melody": {
          "type": "string"
        },
        "scale": {
          "type": "string"
        }
      },
      "required": [
        "chords",
        "scale",
        "bass",
        "melody",
        "drums"
      ],
      "type": "object"
    },
    "PlaySurface": {
      "properties": {
        "bank": {
          "anyOf": [
            {
              "$ref": "#/$defs/PadBank"
            },
            {
              "type": "null"
            }
          ]
        },
        "can_shift_down": {
          "type": "boolean"
        },
        "can_shift_up": {
          "type": "boolean"
        },
        "kind": {
          "$ref": "#/$defs/SurfaceKind"
        },
        "midi": {
          "items": {
            "$ref": "#/$defs/MidiKey"
          },
          "type": "array"
        },
        "octave": {
          "format": "int8",
          "maximum": 127,
          "minimum": -128,
          "type": "integer"
        },
        "pads": {
          "items": {
            "$ref": "#/$defs/PadView"
          },
          "type": "array"
        },
        "scale_lock": {
          "type": "boolean"
        },
        "track": {
          "anyOf": [
            {
              "$ref": "#/$defs/TrackId"
            },
            {
              "type": "null"
            }
          ]
        },
        "velocity": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        }
      },
      "required": [
        "kind",
        "pads",
        "velocity",
        "scale_lock",
        "octave",
        "can_shift_down",
        "can_shift_up",
        "midi"
      ],
      "type": "object"
    },
    "PresetId": {
      "type": "string"
    },
    "PresetView": {
      "properties": {
        "about": {
          "type": "string"
        },
        "module": {
          "type": "string"
        },
        "name": {
          "type": "string"
        },
        "preset": {
          "$ref": "#/$defs/PresetId"
        },
        "purpose": {
          "anyOf": [
            {
              "$ref": "#/$defs/Purpose"
            },
            {
              "type": "null"
            }
          ]
        }
      },
      "required": [
        "preset",
        "name",
        "module",
        "about"
      ],
      "type": "object"
    },
    "Preview": {
      "oneOf": [
        {
          "properties": {
            "song": {
              "$ref": "#/$defs/SongId"
            },
            "type": {
              "const": "song",
              "type": "string"
            }
          },
          "required": [
            "type",
            "song"
          ],
          "type": "object"
        }
      ]
    },
    "Profile": {
      "properties": {
        "theme": {
          "$ref": "#/$defs/Theme"
        }
      },
      "required": [
        "theme"
      ],
      "type": "object"
    },
    "ProgressWords": {
      "additionalProperties": false,
      "properties": {
        "analysing": {
          "type": "string"
        },
        "cancel": {
          "type": "string"
        },
        "fetching": {
          "type": "string"
        },
        "reading": {
          "type": "string"
        },
        "storing": {
          "type": "string"
        },
        "uploading": {
          "type": "string"
        }
      },
      "required": [
        "reading",
        "fetching",
        "analysing",
        "storing",
        "uploading",
        "cancel"
      ],
      "type": "object"
    },
    "ProjectMeta": {
      "properties": {
        "can_redo": {
          "type": "boolean"
        },
        "can_undo": {
          "type": "boolean"
        },
        "current_pattern": {
          "$ref": "#/$defs/PatternId"
        },
        "key": {
          "$ref": "#/$defs/Key"
        },
        "key_name": {
          "type": "string"
        },
        "length_seconds": {
          "format": "double",
          "type": "number"
        },
        "name": {
          "type": "string"
        },
        "patterns": {
          "items": {
            "$ref": "#/$defs/PatternId"
          },
          "type": "array"
        },
        "song": {
          "$ref": "#/$defs/SongId"
        },
        "tempo_cbpm": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        }
      },
      "required": [
        "song",
        "name",
        "tempo_cbpm",
        "key",
        "key_name",
        "current_pattern",
        "patterns",
        "length_seconds",
        "can_undo",
        "can_redo"
      ],
      "type": "object"
    },
    "Purpose": {
      "enum": [
        "bass",
        "keys",
        "pad",
        "lead",
        "pluck",
        "texture",
        "kick",
        "snare",
        "clap",
        "closed_hat",
        "open_hat",
        "percussion"
      ],
      "type": "string"
    },
    "PurposeView": {
      "properties": {
        "name": {
          "type": "string"
        },
        "purpose": {
          "$ref": "#/$defs/Purpose"
        }
      },
      "required": [
        "purpose",
        "name"
      ],
      "type": "object"
    },
    "Reason": {
      "oneOf": [
        {
          "properties": {
            "type": {
              "const": "not_ready",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "no_song_open",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "song_open",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_song",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "song": {
              "$ref": "#/$defs/SongId"
            },
            "type": {
              "const": "song_damaged",
              "type": "string"
            }
          },
          "required": [
            "type",
            "song"
          ],
          "type": "object"
        },
        {
          "properties": {
            "song": {
              "$ref": "#/$defs/SongId"
            },
            "type": {
              "const": "song_too_new",
              "type": "string"
            }
          },
          "required": [
            "type",
            "song"
          ],
          "type": "object"
        },
        {
          "properties": {
            "song": {
              "$ref": "#/$defs/SongId"
            },
            "type": {
              "const": "song_unavailable",
              "type": "string"
            }
          },
          "required": [
            "type",
            "song"
          ],
          "type": "object"
        },
        {
          "properties": {
            "module": {
              "type": "string"
            },
            "song": {
              "anyOf": [
                {
                  "$ref": "#/$defs/SongId"
                },
                {
                  "type": "null"
                }
              ]
            },
            "type": {
              "const": "module_too_new",
              "type": "string"
            }
          },
          "required": [
            "type",
            "module"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "storage_unavailable",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_track",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_row",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_step",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_note",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_lock",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_command",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_pattern",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_instrument",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_insert",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_slot",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_bus",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_param",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_module",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_preset",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_template",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_chord",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_song_row",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "cannot_audition",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "wrong_track_kind",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "out_of_range",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "limit": {
              "$ref": "#/$defs/Limit"
            },
            "type": {
              "const": "limit_reached",
              "type": "string"
            }
          },
          "required": [
            "type",
            "limit"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "gesture_cancelled",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "gesture_entangled",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "nothing_to_undo",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "nothing_to_redo",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "invalid_file",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "storage_failed",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "invalid_document",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unreadable",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "no_sidechain",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "exporting",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "not_exporting",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "agent_may_not",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "approval_pending",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_request",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_page",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_offer",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "steps_in_the_way",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_sample",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_slice",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "not_a_sampler",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "not_resampling",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "already_resampling",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "unknown_kit",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "problem": {
              "$ref": "#/$defs/SampleProblem"
            },
            "type": {
              "const": "sample_refused",
              "type": "string"
            }
          },
          "required": [
            "type",
            "problem"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "sample_in_use",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "held_bytes": {
              "format": "uint32",
              "minimum": 0,
              "type": "integer"
            },
            "most_bytes": {
              "format": "uint32",
              "minimum": 0,
              "type": "integer"
            },
            "place": {
              "$ref": "#/$defs/RoomPlace"
            },
            "sample_bytes": {
              "format": "uint32",
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "sample_no_room",
              "type": "string"
            }
          },
          "required": [
            "type",
            "place",
            "sample_bytes",
            "held_bytes",
            "most_bytes"
          ],
          "type": "object"
        },
        {
          "properties": {
            "root": {
              "type": "string"
            },
            "type": {
              "const": "chord_keeps_its_root",
              "type": "string"
            }
          },
          "required": [
            "type",
            "root"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "kit_keeps_a_row",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        }
      ]
    },
    "RefusedWords": {
      "additionalProperties": false,
      "properties": {
        "cancelled": {
          "type": "string"
        },
        "damaged": {
          "type": "string"
        },
        "decoder_failed": {
          "type": "string"
        },
        "file_too_large": {
          "type": "string"
        },
        "in_use": {
          "type": "string"
        },
        "kit_unavailable": {
          "type": "string"
        },
        "no_room_bank": {
          "type": "string"
        },
        "no_room_engine": {
          "type": "string"
        },
        "no_room_song": {
          "type": "string"
        },
        "no_room_storage": {
          "type": "string"
        },
        "not_audio": {
          "type": "string"
        },
        "out_of_memory": {
          "type": "string"
        },
        "silent": {
          "type": "string"
        },
        "storage_full": {
          "type": "string"
        },
        "too_long": {
          "type": "string"
        },
        "too_many_channels": {
          "type": "string"
        },
        "unusual_rate": {
          "type": "string"
        }
      },
      "required": [
        "not_audio",
        "too_long",
        "too_many_channels",
        "unusual_rate",
        "silent",
        "file_too_large",
        "out_of_memory",
        "decoder_failed",
        "cancelled",
        "storage_full",
        "kit_unavailable",
        "in_use",
        "damaged",
        "no_room_song",
        "no_room_bank",
        "no_room_storage",
        "no_room_engine"
      ],
      "type": "object"
    },
    "Rejected": {
      "properties": {
        "gesture_id": {
          "anyOf": [
            {
              "$ref": "#/$defs/GestureId"
            },
            {
              "type": "null"
            }
          ]
        },
        "reason": {
          "$ref": "#/$defs/Reason"
        },
        "turn": {
          "anyOf": [
            {
              "$ref": "#/$defs/TurnId"
            },
            {
              "type": "null"
            }
          ]
        }
      },
      "required": [
        "reason"
      ],
      "type": "object"
    },
    "RequestId": {
      "format": "uint32",
      "minimum": 0,
      "type": "integer"
    },
    "ResampleSource": {
      "oneOf": [
        {
          "properties": {
            "type": {
              "const": "master",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "track",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track"
          ],
          "type": "object"
        }
      ]
    },
    "RoleKind": {
      "enum": [
        "chord_tone",
        "passing",
        "neighbour",
        "leap",
        "resolution",
        "colour",
        "outside"
      ],
      "type": "string"
    },
    "RoleView": {
      "properties": {
        "about": {
          "type": "string"
        },
        "name": {
          "type": "string"
        },
        "role": {
          "$ref": "#/$defs/TrackRole"
        }
      },
      "required": [
        "role",
        "name",
        "about"
      ],
      "type": "object"
    },
    "RoomPlace": {
      "enum": [
        "song",
        "bank",
        "storage",
        "engine"
      ],
      "type": "string"
    },
    "RowId": {
      "format": "uint8",
      "maximum": 255,
      "minimum": 0,
      "type": "integer"
    },
    "SaidOfAdded": {
      "additionalProperties": false,
      "properties": {
        "fifth": {
          "type": "string"
        },
        "flat_fifth": {
          "type": "string"
        },
        "flat_ninth": {
          "type": "string"
        },
        "flat_seventh": {
          "type": "string"
        },
        "flat_sixth": {
          "type": "string"
        },
        "fourth": {
          "type": "string"
        },
        "major_seventh": {
          "type": "string"
        },
        "major_third": {
          "type": "string"
        },
        "minor_third": {
          "type": "string"
        },
        "ninth": {
          "type": "string"
        },
        "second": {
          "type": "string"
        },
        "sharp_fifth": {
          "type": "string"
        },
        "sharp_fourth": {
          "type": "string"
        },
        "sharp_ninth": {
          "type": "string"
        },
        "sixth": {
          "type": "string"
        }
      },
      "required": [
        "flat_ninth",
        "second",
        "ninth",
        "minor_third",
        "sharp_ninth",
        "major_third",
        "fourth",
        "flat_fifth",
        "sharp_fourth",
        "fifth",
        "sharp_fifth",
        "flat_sixth",
        "sixth",
        "flat_seventh",
        "major_seventh"
      ],
      "type": "object"
    },
    "SaidOfBelow": {
      "additionalProperties": false,
      "properties": {
        "fifth": {
          "type": "string"
        },
        "outside": {
          "type": "string"
        },
        "seventh": {
          "type": "string"
        },
        "third": {
          "type": "string"
        },
        "tone": {
          "type": "string"
        }
      },
      "required": [
        "third",
        "fifth",
        "seventh",
        "tone",
        "outside"
      ],
      "type": "object"
    },
    "SaidOfQuality": {
      "additionalProperties": false,
      "properties": {
        "augmented": {
          "type": "string"
        },
        "diminished": {
          "type": "string"
        },
        "diminished7": {
          "type": "string"
        },
        "dominant7": {
          "type": "string"
        },
        "dominant9": {
          "type": "string"
        },
        "half_diminished7": {
          "type": "string"
        },
        "major": {
          "type": "string"
        },
        "major7": {
          "type": "string"
        },
        "major9": {
          "type": "string"
        },
        "minor": {
          "type": "string"
        },
        "minor7": {
          "type": "string"
        },
        "minor9": {
          "type": "string"
        },
        "sus2": {
          "type": "string"
        },
        "sus4": {
          "type": "string"
        }
      },
      "required": [
        "major",
        "minor",
        "diminished",
        "augmented",
        "sus2",
        "sus4",
        "major7",
        "minor7",
        "dominant7",
        "half_diminished7",
        "diminished7",
        "major9",
        "minor9",
        "dominant9"
      ],
      "type": "object"
    },
    "SaidOfRemoved": {
      "additionalProperties": false,
      "properties": {
        "fifth": {
          "type": "string"
        },
        "other": {
          "type": "string"
        },
        "third": {
          "type": "string"
        }
      },
      "required": [
        "third",
        "fifth",
        "other"
      ],
      "type": "object"
    },
    "SaidOfWhole": {
      "additionalProperties": false,
      "properties": {
        "added": {
          "$ref": "#/$defs/SaidOfAdded"
        },
        "and": {
          "type": "string"
        },
        "bare": {
          "type": "string"
        },
        "base": {
          "$ref": "#/$defs/SaidOfQuality"
        },
        "removed": {
          "$ref": "#/$defs/SaidOfRemoved"
        },
        "shape": {
          "type": "string"
        }
      },
      "required": [
        "shape",
        "and",
        "bare",
        "base",
        "added",
        "removed"
      ],
      "type": "object"
    },
    "SampleBank": {
      "properties": {
        "budget": {
          "$ref": "#/$defs/Budget"
        },
        "samples": {
          "items": {
            "$ref": "#/$defs/BankSample"
          },
          "type": "array"
        }
      },
      "required": [
        "samples",
        "budget"
      ],
      "type": "object"
    },
    "SampleId": {
      "format": "uint16",
      "maximum": 65535,
      "minimum": 0,
      "type": "integer"
    },
    "SampleList": {
      "properties": {
        "resampling": {
          "anyOf": [
            {
              "$ref": "#/$defs/ResampleSource"
            },
            {
              "type": "null"
            }
          ]
        },
        "samples": {
          "items": {
            "$ref": "#/$defs/SampleView"
          },
          "type": "array"
        }
      },
      "required": [
        "samples"
      ],
      "type": "object"
    },
    "SampleMode": {
      "oneOf": [
        {
          "properties": {
            "root": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "pitched",
              "type": "string"
            }
          },
          "required": [
            "type",
            "root"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "sliced",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        }
      ]
    },
    "SampleProblem": {
      "enum": [
        "not_audio",
        "too_long",
        "too_many_channels",
        "unusual_rate",
        "silent",
        "file_too_large",
        "out_of_memory",
        "decoder_failed",
        "cancelled",
        "storage_full",
        "kit_unavailable"
      ],
      "type": "string"
    },
    "SampleUseView": {
      "properties": {
        "cut": {
          "anyOf": [
            {
              "$ref": "#/$defs/SliceBy"
            },
            {
              "type": "null"
            }
          ]
        },
        "mode": {
          "$ref": "#/$defs/SampleMode"
        },
        "parts": {
          "items": {
            "$ref": "#/$defs/SlicePart"
          },
          "type": "array"
        },
        "sample": {
          "$ref": "#/$defs/SampleId"
        },
        "slices": {
          "items": {
            "format": "uint32",
            "minimum": 0,
            "type": "integer"
          },
          "type": "array"
        },
        "ways": {
          "$ref": "#/$defs/CutWays"
        }
      },
      "required": [
        "sample",
        "mode",
        "slices",
        "parts",
        "ways"
      ],
      "type": "object"
    },
    "SampleView": {
      "properties": {
        "channels": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "frames": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        },
        "name": {
          "type": "string"
        },
        "peaks": {
          "items": {
            "format": "int8",
            "maximum": 127,
            "minimum": -128,
            "type": "integer"
          },
          "type": "array"
        },
        "sample": {
          "$ref": "#/$defs/SampleId"
        }
      },
      "required": [
        "sample",
        "name",
        "frames",
        "channels",
        "peaks"
      ],
      "type": "object"
    },
    "SampleWords": {
      "additionalProperties": false,
      "properties": {
        "bank": {
          "$ref": "#/$defs/BankWords"
        },
        "progress": {
          "$ref": "#/$defs/ProgressWords"
        },
        "refused": {
          "$ref": "#/$defs/RefusedWords"
        },
        "screen": {
          "$ref": "#/$defs/SamplerWords"
        }
      },
      "required": [
        "screen",
        "bank",
        "progress",
        "refused"
      ],
      "type": "object"
    },
    "SamplerWords": {
      "additionalProperties": false,
      "properties": {
        "arrived_sliced": {
          "type": "string"
        },
        "arrived_whole": {
          "type": "string"
        },
        "bank": {
          "type": "string"
        },
        "by_equal": {
          "type": "string"
        },
        "by_equal_help": {
          "type": "string"
        },
        "by_grid": {
          "type": "string"
        },
        "by_grid_help": {
          "type": "string"
        },
        "by_hits": {
          "type": "string"
        },
        "by_hits_help": {
          "type": "string"
        },
        "eighth": {
          "type": "string"
        },
        "grid_step": {
          "type": "string"
        },
        "import": {
          "type": "string"
        },
        "import_note": {
          "type": "string"
        },
        "menu": {
          "type": "string"
        },
        "none": {
          "type": "string"
        },
        "pad_bank": {
          "type": "string"
        },
        "pads_back": {
          "type": "string"
        },
        "pads_forward": {
          "type": "string"
        },
        "parts": {
          "type": "string"
        },
        "picture": {
          "type": "string"
        },
        "picture_help": {
          "type": "string"
        },
        "resample": {
          "type": "string"
        },
        "resample_note": {
          "type": "string"
        },
        "resample_stop": {
          "type": "string"
        },
        "reverse": {
          "type": "string"
        },
        "reverse_help": {
          "type": "string"
        },
        "sensitivity": {
          "type": "string"
        },
        "sensitivity_help": {
          "type": "string"
        },
        "sixteenth": {
          "type": "string"
        },
        "slice_count": {
          "type": "string"
        },
        "slice_name": {
          "type": "string"
        },
        "slices": {
          "type": "string"
        },
        "slices_help": {
          "type": "string"
        },
        "thirty_second": {
          "type": "string"
        },
        "to_pattern": {
          "type": "string"
        },
        "to_pattern_note": {
          "type": "string"
        },
        "welcome_import": {
          "type": "string"
        },
        "welcome_kits": {
          "type": "string"
        },
        "welcome_note": {
          "type": "string"
        },
        "welcome_title": {
          "type": "string"
        },
        "whole": {
          "type": "string"
        },
        "whole_help": {
          "type": "string"
        },
        "zoom_help": {
          "type": "string"
        },
        "zoom_slice": {
          "type": "string"
        },
        "zoom_whole": {
          "type": "string"
        }
      },
      "required": [
        "menu",
        "none",
        "import",
        "import_note",
        "welcome_title",
        "welcome_note",
        "welcome_import",
        "welcome_kits",
        "whole",
        "whole_help",
        "slices",
        "slices_help",
        "by_hits",
        "by_hits_help",
        "by_equal",
        "by_equal_help",
        "by_grid",
        "by_grid_help",
        "sensitivity",
        "sensitivity_help",
        "parts",
        "grid_step",
        "eighth",
        "sixteenth",
        "thirty_second",
        "arrived_sliced",
        "arrived_whole",
        "slice_count",
        "reverse",
        "reverse_help",
        "zoom_slice",
        "zoom_whole",
        "zoom_help",
        "pad_bank",
        "pads_back",
        "pads_forward",
        "slice_name",
        "to_pattern",
        "to_pattern_note",
        "picture",
        "picture_help",
        "resample",
        "resample_note",
        "resample_stop",
        "bank"
      ],
      "type": "object"
    },
    "ScaleId": {
      "enum": [
        "major",
        "natural_minor",
        "dorian",
        "phrygian",
        "lydian",
        "mixolydian",
        "harmonic_minor",
        "minor_pentatonic",
        "major_pentatonic",
        "chromatic"
      ],
      "type": "string"
    },
    "ScaleView": {
      "properties": {
        "about": {
          "type": "string"
        },
        "name": {
          "type": "string"
        },
        "scale": {
          "$ref": "#/$defs/ScaleId"
        }
      },
      "required": [
        "scale",
        "name",
        "about"
      ],
      "type": "object"
    },
    "ScreenWords": {
      "additionalProperties": false,
      "properties": {
        "effects": {
          "$ref": "#/$defs/EffectsWords"
        },
        "here": {
          "$ref": "#/$defs/HereWords"
        },
        "loop_menu": {
          "$ref": "#/$defs/LoopMenuWords"
        },
        "pitch_window": {
          "$ref": "#/$defs/PitchWindowWords"
        },
        "track_menu": {
          "$ref": "#/$defs/TrackMenuWords"
        }
      },
      "required": [
        "track_menu",
        "here",
        "loop_menu",
        "pitch_window",
        "effects"
      ],
      "type": "object"
    },
    "ShapeTone": {
      "properties": {
        "added": {
          "type": "boolean"
        },
        "in_key": {
          "type": "boolean"
        },
        "makes": {
          "type": [
            "string",
            "null"
          ]
        },
        "name": {
          "type": "string"
        },
        "pitch": {
          "$ref": "#/$defs/PitchClass"
        },
        "role": {
          "type": [
            "string",
            "null"
          ]
        },
        "sounds": {
          "type": "boolean"
        }
      },
      "required": [
        "pitch",
        "name",
        "sounds",
        "added",
        "in_key"
      ],
      "type": "object"
    },
    "ShaperBelowWords": {
      "additionalProperties": false,
      "properties": {
        "fourth": {
          "type": "string"
        },
        "ninth": {
          "type": "string"
        },
        "other": {
          "type": "string"
        },
        "root": {
          "type": "string"
        },
        "second": {
          "type": "string"
        },
        "seventh": {
          "type": "string"
        },
        "sixth": {
          "type": "string"
        }
      },
      "required": [
        "root",
        "second",
        "fourth",
        "sixth",
        "seventh",
        "ninth",
        "other"
      ],
      "type": "object"
    },
    "ShaperKindWords": {
      "additionalProperties": false,
      "properties": {
        "major": {
          "$ref": "#/$defs/ChordWord"
        },
        "minor": {
          "$ref": "#/$defs/ChordWord"
        }
      },
      "required": [
        "major",
        "minor"
      ],
      "type": "object"
    },
    "ShaperSaidWords": {
      "additionalProperties": false,
      "properties": {
        "added": {
          "$ref": "#/$defs/SaidOfAdded"
        },
        "below": {
          "$ref": "#/$defs/SaidOfBelow"
        },
        "quality": {
          "$ref": "#/$defs/SaidOfQuality"
        },
        "removed": {
          "$ref": "#/$defs/SaidOfRemoved"
        },
        "whole": {
          "$ref": "#/$defs/SaidOfWhole"
        }
      },
      "required": [
        "quality",
        "added",
        "removed",
        "below",
        "whole"
      ],
      "type": "object"
    },
    "ShaperWords": {
      "additionalProperties": false,
      "properties": {
        "added": {
          "type": "string"
        },
        "adding": {
          "type": "string"
        },
        "back": {
          "$ref": "#/$defs/ChordWord"
        },
        "becoming": {
          "type": "string"
        },
        "below": {
          "$ref": "#/$defs/ShaperBelowWords"
        },
        "hear": {
          "type": "string"
        },
        "instead": {
          "$ref": "#/$defs/ChordWord"
        },
        "kind": {
          "$ref": "#/$defs/ChordWord"
        },
        "kinds": {
          "$ref": "#/$defs/ShaperKindWords"
        },
        "lowest": {
          "$ref": "#/$defs/ChordWord"
        },
        "notes": {
          "$ref": "#/$defs/ChordWord"
        },
        "outside_key": {
          "type": "string"
        },
        "removing": {
          "type": "string"
        },
        "root_stays": {
          "type": "string"
        },
        "said": {
          "$ref": "#/$defs/ShaperSaidWords"
        }
      },
      "required": [
        "notes",
        "lowest",
        "adding",
        "removing",
        "root_stays",
        "added",
        "outside_key",
        "hear",
        "back",
        "instead",
        "kind",
        "becoming",
        "kinds",
        "below",
        "said"
      ],
      "type": "object"
    },
    "SliceBy": {
      "oneOf": [
        {
          "properties": {
            "sensitivity": {
              "format": "float",
              "type": "number"
            },
            "type": {
              "const": "onsets",
              "type": "string"
            }
          },
          "required": [
            "type",
            "sensitivity"
          ],
          "type": "object"
        },
        {
          "properties": {
            "parts": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "equal",
              "type": "string"
            }
          },
          "required": [
            "type",
            "parts"
          ],
          "type": "object"
        },
        {
          "properties": {
            "step": {
              "$ref": "#/$defs/StepDiv"
            },
            "type": {
              "const": "grid",
              "type": "string"
            }
          },
          "required": [
            "type",
            "step"
          ],
          "type": "object"
        }
      ]
    },
    "SlicePart": {
      "properties": {
        "end": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        },
        "first": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        },
        "number": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "pitch": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "reversed": {
          "type": "boolean"
        },
        "slice": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        }
      },
      "required": [
        "slice",
        "number",
        "pitch",
        "first",
        "end",
        "reversed"
      ],
      "type": "object"
    },
    "SlotHelp": {
      "properties": {
        "bypass": {
          "$ref": "#/$defs/HelpText"
        },
        "sidechain": {
          "$ref": "#/$defs/HelpText"
        },
        "wet": {
          "$ref": "#/$defs/HelpText"
        }
      },
      "required": [
        "wet",
        "bypass",
        "sidechain"
      ],
      "type": "object"
    },
    "SlotView": {
      "properties": {
        "kind": {
          "$ref": "#/$defs/ModKind"
        },
        "name": {
          "type": "string"
        },
        "params": {
          "items": {
            "$ref": "#/$defs/ParamValue"
          },
          "type": "array"
        },
        "target": {
          "anyOf": [
            {
              "$ref": "#/$defs/TargetView"
            },
            {
              "type": "null"
            }
          ]
        },
        "targets": {
          "items": {
            "$ref": "#/$defs/TargetView"
          },
          "type": "array"
        }
      },
      "required": [
        "kind",
        "name",
        "params",
        "targets"
      ],
      "type": "object"
    },
    "Song": {
      "properties": {
        "can_add": {
          "type": "boolean"
        },
        "rows": {
          "items": {
            "$ref": "#/$defs/SongRowView"
          },
          "type": "array"
        },
        "selected": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": [
            "integer",
            "null"
          ]
        }
      },
      "required": [
        "rows",
        "can_add"
      ],
      "type": "object"
    },
    "SongEntry": {
      "properties": {
        "length_seconds": {
          "format": "double",
          "type": "number"
        },
        "name": {
          "type": "string"
        },
        "song": {
          "$ref": "#/$defs/SongId"
        },
        "status": {
          "$ref": "#/$defs/SongStatus"
        }
      },
      "required": [
        "song",
        "name",
        "length_seconds",
        "status"
      ],
      "type": "object"
    },
    "SongId": {
      "format": "uint32",
      "minimum": 0,
      "type": "integer"
    },
    "SongList": {
      "properties": {
        "songs": {
          "items": {
            "$ref": "#/$defs/SongEntry"
          },
          "type": "array"
        }
      },
      "required": [
        "songs"
      ],
      "type": "object"
    },
    "SongRowView": {
      "properties": {
        "bars": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "can_remove": {
          "type": "boolean"
        },
        "can_repeat_less": {
          "type": "boolean"
        },
        "can_repeat_more": {
          "type": "boolean"
        },
        "length_ticks": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        },
        "muted": {
          "items": {
            "$ref": "#/$defs/TrackId"
          },
          "type": "array"
        },
        "name": {
          "type": "string"
        },
        "pattern": {
          "$ref": "#/$defs/PatternId"
        },
        "repeats": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "row": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "total_bars": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        }
      },
      "required": [
        "row",
        "pattern",
        "name",
        "bars",
        "repeats",
        "length_ticks",
        "total_bars",
        "muted",
        "can_repeat_less",
        "can_repeat_more",
        "can_remove"
      ],
      "type": "object"
    },
    "SongStatus": {
      "enum": [
        "ready",
        "damaged",
        "newer",
        "newer_module",
        "unavailable"
      ],
      "type": "string"
    },
    "Spice": {
      "enum": [
        "safe",
        "warm",
        "bold",
        "surprising"
      ],
      "type": "string"
    },
    "SpiceWords": {
      "additionalProperties": false,
      "properties": {
        "bold": {
          "type": "string"
        },
        "safe": {
          "type": "string"
        },
        "surprising": {
          "type": "string"
        },
        "warm": {
          "type": "string"
        }
      },
      "required": [
        "safe",
        "warm",
        "bold",
        "surprising"
      ],
      "type": "object"
    },
    "StepDiv": {
      "enum": [
        "eighth",
        "eighth_triplet",
        "sixteenth",
        "sixteenth_triplet",
        "thirty_second"
      ],
      "type": "string"
    },
    "StepHelp": {
      "properties": {
        "condition": {
          "$ref": "#/$defs/HelpText"
        },
        "gate": {
          "$ref": "#/$defs/HelpText"
        },
        "instrument": {
          "$ref": "#/$defs/HelpText"
        },
        "ramp": {
          "$ref": "#/$defs/HelpText"
        },
        "random": {
          "$ref": "#/$defs/HelpText"
        }
      },
      "required": [
        "condition",
        "gate",
        "instrument",
        "ramp",
        "random"
      ],
      "type": "object"
    },
    "StepView": {
      "properties": {
        "commands": {
          "items": {
            "$ref": "#/$defs/CommandView"
          },
          "type": "array"
        },
        "condition": {
          "$ref": "#/$defs/Condition"
        },
        "condition_text": {
          "type": "string"
        },
        "instrument": {
          "anyOf": [
            {
              "$ref": "#/$defs/InstrumentId"
            },
            {
              "type": "null"
            }
          ]
        },
        "locks": {
          "items": {
            "$ref": "#/$defs/LockView"
          },
          "type": "array"
        },
        "notes": {
          "items": {
            "$ref": "#/$defs/NoteView"
          },
          "type": "array"
        },
        "params": {
          "items": {
            "$ref": "#/$defs/ParamValue"
          },
          "type": "array"
        },
        "probability": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "row": {
          "$ref": "#/$defs/RowId"
        },
        "step": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "strikes": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        }
      },
      "required": [
        "row",
        "step",
        "notes",
        "probability",
        "condition",
        "condition_text",
        "params",
        "locks",
        "commands",
        "strikes"
      ],
      "type": "object"
    },
    "SurfaceKind": {
      "enum": [
        "keys",
        "kit_pads",
        "slice_pads"
      ],
      "type": "string"
    },
    "Swing": {
      "properties": {
        "delay_ticks": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "interval": {
          "$ref": "#/$defs/StepDiv"
        }
      },
      "required": [
        "interval",
        "delay_ticks"
      ],
      "type": "object"
    },
    "SynthPage": {
      "oneOf": [
        {
          "properties": {
            "type": {
              "const": "main",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "name": {
              "type": "string"
            },
            "part": {
              "default": null,
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": [
                "integer",
                "null"
              ]
            },
            "type": {
              "const": "named",
              "type": "string"
            }
          },
          "required": [
            "type",
            "name"
          ],
          "type": "object"
        },
        {
          "properties": {
            "slot": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "slot",
              "type": "string"
            }
          },
          "required": [
            "type",
            "slot"
          ],
          "type": "object"
        }
      ]
    },
    "TargetView": {
      "properties": {
        "name": {
          "type": "string"
        },
        "owner": {
          "type": "string"
        },
        "target": {
          "$ref": "#/$defs/ModTarget"
        }
      },
      "required": [
        "target",
        "name",
        "owner"
      ],
      "type": "object"
    },
    "Telemetry": {
      "properties": {
        "active_voices": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        },
        "frame": {
          "format": "uint64",
          "minimum": 0,
          "type": "integer"
        },
        "load": {
          "format": "float",
          "type": "number"
        },
        "meter": {
          "format": "float",
          "type": "number"
        },
        "metered": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "mod_instrument": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "mod_slots": {
          "items": {
            "format": "float",
            "type": "number"
          },
          "maxItems": 4,
          "minItems": 4,
          "type": "array"
        },
        "pattern": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "peak_left": {
          "format": "float",
          "type": "number"
        },
        "peak_right": {
          "format": "float",
          "type": "number"
        },
        "playhead_instrument": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "playheads": {
          "items": {
            "format": "uint32",
            "minimum": 0,
            "type": "integer"
          },
          "maxItems": 4,
          "minItems": 4,
          "type": "array"
        },
        "playing": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "queued": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "row_start": {
          "format": "uint64",
          "minimum": 0,
          "type": "integer"
        },
        "song_row": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "stage_fader": {
          "format": "float",
          "type": "number"
        },
        "stages_buses": {
          "items": {
            "format": "float",
            "type": "number"
          },
          "maxItems": 12,
          "minItems": 12,
          "type": "array"
        },
        "stages_master": {
          "items": {
            "format": "float",
            "type": "number"
          },
          "maxItems": 6,
          "minItems": 6,
          "type": "array"
        },
        "stages_track": {
          "items": {
            "format": "float",
            "type": "number"
          },
          "maxItems": 6,
          "minItems": 6,
          "type": "array"
        },
        "tempo_cbpm": {
          "format": "uint32",
          "minimum": 0,
          "type": "integer"
        },
        "tick": {
          "format": "uint64",
          "minimum": 0,
          "type": "integer"
        },
        "track_peaks": {
          "items": {
            "format": "float",
            "type": "number"
          },
          "maxItems": 16,
          "minItems": 16,
          "type": "array"
        }
      },
      "required": [
        "frame",
        "peak_left",
        "peak_right",
        "active_voices",
        "tempo_cbpm",
        "tick",
        "row_start",
        "pattern",
        "queued",
        "playing",
        "track_peaks",
        "mod_slots",
        "mod_instrument",
        "load",
        "song_row",
        "meter",
        "metered",
        "playheads",
        "playhead_instrument",
        "stages_track",
        "stage_fader",
        "stages_buses",
        "stages_master"
      ],
      "type": "object"
    },
    "TemplateId": {
      "type": "string"
    },
    "TermView": {
      "properties": {
        "name": {
          "type": "string"
        },
        "text": {
          "type": "string"
        }
      },
      "required": [
        "name",
        "text"
      ],
      "type": "object"
    },
    "Theme": {
      "enum": [
        "system",
        "light",
        "dark"
      ],
      "type": "string"
    },
    "TrackGrid": {
      "properties": {
        "bar_starts": {
          "items": {
            "format": "uint16",
            "maximum": 65535,
            "minimum": 0,
            "type": "integer"
          },
          "type": "array"
        },
        "clip": {
          "anyOf": [
            {
              "$ref": "#/$defs/ClipId"
            },
            {
              "type": "null"
            }
          ]
        },
        "columns": {
          "items": {
            "format": "uint16",
            "maximum": 65535,
            "minimum": 0,
            "type": "integer"
          },
          "type": "array"
        },
        "group_starts": {
          "items": {
            "format": "uint16",
            "maximum": 65535,
            "minimum": 0,
            "type": "integer"
          },
          "type": "array"
        },
        "shared": {
          "type": "boolean"
        },
        "step": {
          "$ref": "#/$defs/StepDiv"
        },
        "step_ticks": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "steps": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "steps_per_bar": {
          "format": "uint16",
          "maximum": 65535,
          "minimum": 0,
          "type": "integer"
        },
        "takes_any_meter": {
          "type": "boolean"
        }
      },
      "required": [
        "shared",
        "step",
        "step_ticks",
        "steps",
        "steps_per_bar",
        "bar_starts",
        "group_starts",
        "columns",
        "takes_any_meter"
      ],
      "type": "object"
    },
    "TrackId": {
      "format": "uint8",
      "maximum": 255,
      "minimum": 0,
      "type": "integer"
    },
    "TrackKindView": {
      "oneOf": [
        {
          "properties": {
            "type": {
              "const": "empty",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "instrument": {
              "$ref": "#/$defs/InstrumentId"
            },
            "line": {
              "anyOf": [
                {
                  "$ref": "#/$defs/Line"
                },
                {
                  "type": "null"
                }
              ]
            },
            "type": {
              "const": "melodic",
              "type": "string"
            }
          },
          "required": [
            "type",
            "instrument"
          ],
          "type": "object"
        },
        {
          "properties": {
            "kits": {
              "items": {
                "type": "string"
              },
              "type": "array"
            },
            "rows": {
              "items": {
                "$ref": "#/$defs/KitRowView"
              },
              "type": "array"
            },
            "type": {
              "const": "kit",
              "type": "string"
            }
          },
          "required": [
            "type",
            "rows",
            "kits"
          ],
          "type": "object"
        },
        {
          "properties": {
            "instrument": {
              "$ref": "#/$defs/InstrumentId"
            },
            "part": {
              "$ref": "#/$defs/ChordPart"
            },
            "type": {
              "const": "chords",
              "type": "string"
            }
          },
          "required": [
            "type",
            "instrument",
            "part"
          ],
          "type": "object"
        }
      ]
    },
    "TrackMenuWords": {
      "additionalProperties": false,
      "properties": {
        "last_row": {
          "type": "string"
        },
        "make_unique": {
          "type": "string"
        },
        "remove": {
          "type": "string"
        },
        "remove_row": {
          "type": "string"
        },
        "removes": {
          "type": "string"
        },
        "removes_row": {
          "type": "string"
        },
        "shared": {
          "type": "string"
        }
      },
      "required": [
        "remove",
        "removes",
        "make_unique",
        "shared",
        "remove_row",
        "removes_row",
        "last_row"
      ],
      "type": "object"
    },
    "TrackMix": {
      "properties": {
        "eq": {
          "items": {
            "$ref": "#/$defs/ParamValue"
          },
          "type": "array"
        },
        "inserts": {
          "items": {
            "$ref": "#/$defs/FxView"
          },
          "type": "array"
        },
        "kind": {
          "$ref": "#/$defs/TrackKindView"
        },
        "mix": {
          "items": {
            "$ref": "#/$defs/ParamValue"
          },
          "type": "array"
        },
        "mute": {
          "type": "boolean"
        },
        "name": {
          "type": "string"
        },
        "range": {
          "anyOf": [
            {
              "$ref": "#/$defs/NoteRange"
            },
            {
              "type": "null"
            }
          ]
        },
        "role": {
          "anyOf": [
            {
              "$ref": "#/$defs/TrackRole"
            },
            {
              "type": "null"
            }
          ]
        },
        "solo": {
          "type": "boolean"
        },
        "track": {
          "$ref": "#/$defs/TrackId"
        }
      },
      "required": [
        "track",
        "name",
        "kind",
        "mix",
        "eq",
        "inserts",
        "mute",
        "solo"
      ],
      "type": "object"
    },
    "TrackRole": {
      "enum": [
        "drums",
        "bass",
        "chords",
        "lead"
      ],
      "type": "string"
    },
    "Transport": {
      "properties": {
        "armed": {
          "type": "boolean"
        },
        "audition": {
          "anyOf": [
            {
              "$ref": "#/$defs/Action"
            },
            {
              "type": "null"
            }
          ]
        },
        "fill": {
          "$ref": "#/$defs/Fill"
        },
        "focus": {
          "anyOf": [
            {
              "$ref": "#/$defs/TrackId"
            },
            {
              "type": "null"
            }
          ]
        },
        "playing": {
          "type": "boolean"
        },
        "preview": {
          "anyOf": [
            {
              "$ref": "#/$defs/Preview"
            },
            {
              "type": "null"
            }
          ]
        },
        "quantise": {
          "format": "uint8",
          "maximum": 255,
          "minimum": 0,
          "type": "integer"
        },
        "song": {
          "type": "boolean"
        }
      },
      "required": [
        "playing",
        "song",
        "armed",
        "quantise",
        "fill"
      ],
      "type": "object"
    },
    "TurnId": {
      "format": "uint32",
      "minimum": 0,
      "type": "integer"
    },
    "View": {
      "oneOf": [
        {
          "properties": {
            "type": {
              "const": "home",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "type": {
              "const": "overview",
              "type": "string"
            }
          },
          "required": [
            "type"
          ],
          "type": "object"
        },
        {
          "properties": {
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "kit_editor",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track"
          ],
          "type": "object"
        },
        {
          "properties": {
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "pitch_editor",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track"
          ],
          "type": "object"
        },
        {
          "properties": {
            "step": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "chord",
              "type": "string"
            }
          },
          "required": [
            "type",
            "step"
          ],
          "type": "object"
        },
        {
          "properties": {
            "row": {
              "format": "uint16",
              "maximum": 65535,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "section",
              "type": "string"
            }
          },
          "required": [
            "type",
            "row"
          ],
          "type": "object"
        },
        {
          "properties": {
            "page": {
              "$ref": "#/$defs/SynthPage"
            },
            "row": {
              "$ref": "#/$defs/RowId"
            },
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "synth",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track",
            "row",
            "page"
          ],
          "type": "object"
        },
        {
          "properties": {
            "track": {
              "$ref": "#/$defs/TrackId"
            },
            "type": {
              "const": "effects",
              "type": "string"
            }
          },
          "required": [
            "type",
            "track"
          ],
          "type": "object"
        },
        {
          "properties": {
            "chain": {
              "$ref": "#/$defs/ChainAddress"
            },
            "slot": {
              "format": "uint8",
              "maximum": 255,
              "minimum": 0,
              "type": "integer"
            },
            "type": {
              "const": "effect",
              "type": "string"
            }
          },
          "required": [
            "type",
            "chain",
            "slot"
          ],
          "type": "object"
        },
        {
          "properties": {
            "chain": {
              "$ref": "#/$defs/ChainAddress"
            },
            "type": {
              "const": "eq",
              "type": "string"
            }
          },
          "required": [
            "type",
            "chain"
          ],
          "type": "object"
        }
      ]
    }
  },
  "$id": "protocol"
};
