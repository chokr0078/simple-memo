"""아이콘 — 남색 바탕의 노란 메모지에 자물쇠. python res/make_icon.py"""
from PIL import Image, ImageDraw
import pathlib
S = 1024
i = Image.new('RGBA', (S, S), (0, 0, 0, 0)); d = ImageDraw.Draw(i)
d.rounded_rectangle((40, 40, 984, 984), 180, fill='#2C3E63')
d.polygon([(200, 180), (824, 180), (824, 660), (660, 844), (200, 844)], fill='#F2CC5B')
d.polygon([(824, 660), (660, 660), (660, 844)], fill='#C99F33')
d.arc((372, 290, 612, 560), 180, 360, fill='#3A3320', width=58); d.rectangle((372, 420, 429, 500), fill='#3A3320'); d.rectangle((555, 420, 612, 500), fill='#3A3320')
d.rounded_rectangle((322, 476, 662, 716), 40, fill='#3A3320'); d.ellipse((460, 556, 524, 620), fill='#F2CC5B')
sz = (256, 128, 64, 48, 32, 24, 20, 16)
i.save(pathlib.Path(__file__).with_name('app.ico'), sizes=[(n, n) for n in sz])
