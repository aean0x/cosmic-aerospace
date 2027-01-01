let
  p = hue: saturation: brightness: intensity: { inherit hue saturation brightness intensity; };
  presets = {
    sky = p 210.0 54.0 98.8 67;
    twilight = p 215.7 100.0 67.8 106;
    sea = p 180.0 75.6 80.4 81;
    leaf = p 112.8 100.0 65.1 64;
    lime = p 84.4 74.7 85.1 64;
    sun = p 52.4 94.4 98.0 53;
    pumpkin = p 36.7 100.0 100.0 81;
    ruby = p 0.0 92.7 80.8 106;
    fuchsia = p 324.0 100.0 100.0 64;
    blush = p 304.5 21.0 98.8 71;
    violet = p 270.0 63.4 63.1 84;
    lavender = p 292.8 39.2 58.0 52;
    taupe = p 44.2 50.0 59.6 64;
    chocolate = p 0.0 65.8 31.0 106;
    slate = p 0.0 0.0 33.3 81;
    frost = p 0.0 0.0 98.8 53;
  };
  names = [
    "sky" "twilight" "sea" "leaf" "lime" "sun" "pumpkin" "ruby"
    "fuchsia" "blush" "violet" "lavender" "taupe" "chocolate" "slate" "frost"
  ];
in
{ inherit presets names; }
