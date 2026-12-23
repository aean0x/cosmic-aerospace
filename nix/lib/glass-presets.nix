# All 16 stock Windows 7 themecpl.dll DWM glass colorization presets
# (OpenGlass/ColorizationPresets.hpp@2117abf4, north-star/02-color-and-surface-system.md,
# and crates/aero-common/src/color.rs).
# HSV (hue in [0..360), saturation/brightness in [0..100]) and DWM alpha intensity [0..255]
# match crates/aero-common/src/dwm.rs::rgb_to_hsv and assets/config/aero-glass-default.ron.
let
  presets = {
    sky = {
      hue = 210.0;
      saturation = 54.0;
      brightness = 98.8;
      intensity = 107;
    };
    twilight = {
      hue = 215.7;
      saturation = 100.0;
      brightness = 67.8;
      intensity = 168;
    };
    sea = {
      hue = 180.0;
      saturation = 75.6;
      brightness = 80.4;
      intensity = 128;
    };
    leaf = {
      hue = 112.8;
      saturation = 100.0;
      brightness = 65.1;
      intensity = 102;
    };
    lime = {
      hue = 84.4;
      saturation = 74.7;
      brightness = 85.1;
      intensity = 102;
    };
    sun = {
      hue = 52.4;
      saturation = 94.4;
      brightness = 98.0;
      intensity = 84;
    };
    pumpkin = {
      hue = 36.7;
      saturation = 100.0;
      brightness = 100.0;
      intensity = 128;
    };
    ruby = {
      hue = 0.0;
      saturation = 92.7;
      brightness = 80.8;
      intensity = 168;
    };
    fuchsia = {
      hue = 324.0;
      saturation = 100.0;
      brightness = 100.0;
      intensity = 102;
    };
    blush = {
      hue = 304.5;
      saturation = 21.0;
      brightness = 98.8;
      intensity = 112;
    };
    violet = {
      hue = 270.0;
      saturation = 63.4;
      brightness = 63.1;
      intensity = 133;
    };
    lavender = {
      hue = 292.8;
      saturation = 39.2;
      brightness = 58.0;
      intensity = 82;
    };
    taupe = {
      hue = 44.2;
      saturation = 50.0;
      brightness = 59.6;
      intensity = 102;
    };
    chocolate = {
      hue = 0.0;
      saturation = 65.8;
      brightness = 31.0;
      intensity = 168;
    };
    slate = {
      hue = 0.0;
      saturation = 0.0;
      brightness = 33.3;
      intensity = 128;
    };
    frost = {
      hue = 0.0;
      saturation = 0.0;
      brightness = 98.8;
      intensity = 84;
    };
  };

  names = [
    "sky"
    "twilight"
    "sea"
    "leaf"
    "lime"
    "sun"
    "pumpkin"
    "ruby"
    "fuchsia"
    "blush"
    "violet"
    "lavender"
    "taupe"
    "chocolate"
    "slate"
    "frost"
  ];
in
{
  inherit presets names;
}
