"""Draw the app icon: a lit screen with two lines of lyrics, in the colours of the app.

Writes resources/icons/app/icon.png (1024 px), icon-256.png, icon.ico and icon.icns, and the side picture of
the Windows installer. Needs Pillow; run it only to change the icon, the files are part of the repository.
"""
from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
OUT = HERE.parent / "resources" / "icons" / "app"
SIZE = 1024
SCALE = 4  # drawn larger, then made smaller: smooth edges
CANVAS = "#15120E"
AMBER = "#EC9C14"
LIGHT = "#F2BB2D"


def box(draw, left, top, right, bottom, radius, fill):
  """A rounded rectangle in units of the 1024 px icon."""
  draw.rounded_rectangle([v * SCALE for v in (left, top, right, bottom)], radius * SCALE, fill=fill)


def draw_icon():
  """The icon at 1024 px."""
  image = Image.new("RGBA", (SIZE * SCALE, SIZE * SCALE), (0, 0, 0, 0))
  draw = ImageDraw.Draw(image)
  box(draw, 48, 48, 976, 976, 208, CANVAS)
  box(draw, 160, 256, 864, 652, 56, AMBER)
  box(draw, 272, 372, 752, 432, 30, CANVAS)
  box(draw, 352, 484, 672, 544, 30, CANVAS)
  box(draw, 480, 652, 544, 748, 0, LIGHT)
  box(draw, 336, 732, 688, 788, 28, LIGHT)
  return image.resize((SIZE, SIZE), Image.LANCZOS)


def draw_side(icon):
  """The picture beside the first and last page of the installer, at twice its size of 164x314."""
  side = Image.new("RGB", (328, 628), CANVAS)
  screen = icon.resize((248, 248), Image.LANCZOS)
  side.paste(screen, (40, 190), screen)
  return side.convert("P", palette=Image.ADAPTIVE)


def main():
  OUT.mkdir(parents=True, exist_ok=True)
  icon = draw_icon()
  icon.save(OUT / "icon.png", optimize=True)
  icon.resize((256, 256), Image.LANCZOS).save(OUT / "icon-256.png", optimize=True)
  icon.save(OUT / "icon.ico", sizes=[(s, s) for s in (16, 24, 32, 48, 64, 128, 256)])
  icon.save(OUT / "icon.icns")
  draw_side(icon).save(HERE / "windows" / "side.bmp")


if __name__ == "__main__":
  main()
