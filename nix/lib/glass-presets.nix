let
  p = hue: saturation: brightness: intensity: { inherit hue saturation brightness intensity; };
  presets = {
    sky = p 210.0 54.0 98.8 75;
    twilight = p 215.7 100.0 67.8 118;
    sea = p 180.0 75.6 80.4 90;
    leaf = p 112.8 100.0 65.1 71;
    lime = p 84.4 74.7 85.1 71;
    sun = p 52.4 94.4 98.0 59;
    pumpkin = p 36.7 100.0 100.0 90;
    ruby = p 0.0 92.7 80.8 118;
    fuchsia = p 324.0 100.0 100.0 71;
    blush = p 304.5 21.0 98.8 78;
    violet = p 270.0 63.4 63.1 93;
    lavender = p 292.8 39.2 58.0 57;
    taupe = p 44.2 50.0 59.6 71;
    chocolate = p 0.0 65.8 31.0 118;
    slate = p 0.0 0.0 33.3 90;
    frost = p 0.0 0.0 98.8 59;
  };
  names = [
    "sky" "twilight" "sea" "leaf" "lime" "sun" "pumpkin" "ruby"
    "fuchsia" "blush" "violet" "lavender" "taupe" "chocolate" "slate" "frost"
  ];
in
{ inherit presets names; }
