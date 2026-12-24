let
  p = hue: saturation: brightness: intensity: { inherit hue saturation brightness intensity; };
  presets = {
    sky = p 210.0 54.0 98.8 107;
    twilight = p 215.7 100.0 67.8 168;
    sea = p 180.0 75.6 80.4 128;
    leaf = p 112.8 100.0 65.1 102;
    lime = p 84.4 74.7 85.1 102;
    sun = p 52.4 94.4 98.0 84;
    pumpkin = p 36.7 100.0 100.0 128;
    ruby = p 0.0 92.7 80.8 168;
    fuchsia = p 324.0 100.0 100.0 102;
    blush = p 304.5 21.0 98.8 112;
    violet = p 270.0 63.4 63.1 133;
    lavender = p 292.8 39.2 58.0 82;
    taupe = p 44.2 50.0 59.6 102;
    chocolate = p 0.0 65.8 31.0 168;
    slate = p 0.0 0.0 33.3 128;
    frost = p 0.0 0.0 98.8 84;
  };
  names = [
    "sky" "twilight" "sea" "leaf" "lime" "sun" "pumpkin" "ruby"
    "fuchsia" "blush" "violet" "lavender" "taupe" "chocolate" "slate" "frost"
  ];
in
{ inherit presets names; }
