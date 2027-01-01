"""소개에 쓸 화면 사진. 지어낸 메모로 찍는다. 보이지 않는 데스크톱에서 돌린다.
    python -X utf8 tests/screenshots.py <빈 폴더> <그림을 둘 폴더>"""
import os, pathlib, sys
to = pathlib.Path(sys.argv[2]).resolve(); sys.argv = ['x', '사진', sys.argv[1]]
exec(pathlib.Path(__file__).with_name('memo_check.py').read_text('utf8').split("if part == '기본':")[0])
WORDS = {
    'ko': ('simple-memo.webp', '모든 메모', '비밀 메모로', ['색', '목록 맨 위에 고정'], ['초록', '파랑', '분홍'], ['주말에 할 일\n베란다 화분 옮기기\n도서관 책 반납\n자전거 바람 넣기', '장보기\n사과, 우유, 달걀\n건전지 두 개', '읽고 싶은 책\n등대지기의 하루\n겨울 바다 여행기', '집 와이파이\n거실 공유기 뒤에 적힌 것']),
    'en': ('simple-memo-en.webp', 'All notes', 'Make it a secret', ['Color', 'Pin to the top'], ['Green', 'Blue', 'Pink'], ['This weekend\nMove the plants inside\nReturn the library books\nPump up the bike tires', 'Shopping\nApples, milk, eggs\nTwo batteries', 'Books to read\nA Day at the Lighthouse\nWinter by the Sea', 'Home Wi-Fi\nThe one behind the router']),
}
for lang, (name, all_, secret, (color, pin), colors, notes) in WORDS.items():
    a = App(lang, APPKIT_LANG=lang); w = [a.notes()[0]]
    for i in range(3): a.click(w[0], NEW); w.append(next(x for x in a.notes(i + 2) if x not in w))
    for x, t in zip(w, notes): type_(x, t); time.sleep(1.2)
    for x, c in zip(w[1:], colors): a.pick(x, color, c)
    a.pick(w[3], secret); a.ask(PW, PW); time.sleep(.6); a.click(w[3], 'lock'); a.pick(w[0], pin); a.click(w[0], 'list'); l = a.list(); time.sleep(.3)
    shot(l, lang); z = u.GetDpiForWindow(V(l)) / 96; k = round(8 * z); im = Image.open(out / f'{lang}.png'); im = im.crop((k, 0, im.width - k, round(430 * z)))
    for x, f in ((w[0], 'a'), (w[3], 'b')): u.SetWindowPos(V(x), None, 0, 0, round(330 * z), round(205 * z), 6); time.sleep(.3); shot(x, f'{lang}{f}')
    A, B = (Image.open(out / f'{lang}{f}.png') for f in 'ab'); g_ = round(20 * z); page = Image.new('RGB', (im.width + A.width + 3 * g_, im.height + 2 * g_), (0x12, 0x14, 0x18)); page.paste(im, (g_, g_)); page.paste(A, (im.width + 2 * g_, g_)); page.paste(B, (im.width + 2 * g_, page.height - g_ - B.height)); page.save(to / name, quality=90); a.kill()
