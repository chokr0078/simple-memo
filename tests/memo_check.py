"""창 시험 — 보이지 않는 데스크톱에서 돌린다. 진짜 메모 폴더와 구글 드라이브는 쓰지 않는다.
    python -X utf8 tests/memo_check.py <기본|비밀|백업|영어> <결과 폴더>
네 부분은 서로 상관없어 동시에 돌려도 된다. 「비밀」은 클립보드를 잠깐 쓴다. 글이면 끝에 되돌리고, 글이 아닌 것이 들어 있으면 건너뛴다."""
import ctypes as C, os, pathlib, re, subprocess, sys, time
from ctypes import wintypes as W
from PIL import Image
u, g, k32 = C.WinDLL('user32'), C.WinDLL('gdi32'), C.WinDLL('kernel32'); V, I = C.c_void_p, C.c_int
S = C.c_ssize_t
for f, r, a in ((u.FindWindowExW, V, [V, V, W.LPCWSTR, W.LPCWSTR]), (u.SendMessageW, S, [V, C.c_uint, C.c_size_t, V]), (u.PostMessageW, I, [V, C.c_uint, C.c_size_t, S]), (u.GetWindowRect, I, [V, V]), (u.GetClientRect, I, [V, V]),
                (u.PrintWindow, I, [V, V, C.c_uint]), (u.GetWindowDC, V, [V]), (g.CreateCompatibleDC, V, [V]), (g.CreateCompatibleBitmap, V, [V, I, I]), (g.SelectObject, V, [V, V]), (g.GetDIBits, I, [V, V, C.c_uint, C.c_uint, V, V, C.c_uint]),
                (u.GetWindowThreadProcessId, W.DWORD, [V, V]), (u.IsWindowVisible, I, [V]), (u.IsWindow, I, [V]), (u.IsWindowEnabled, I, [V]), (u.GetWindowTextW, I, [V, W.LPWSTR, I]), (u.GetDlgItem, V, [V, I]), (u.GetDpiForWindow, C.c_uint, [V]), (u.GetClassNameW, I, [V, W.LPWSTR, I]),
                (u.GetMenuItemCount, I, [V]), (u.GetMenuStringW, I, [V, C.c_uint, W.LPWSTR, I, C.c_uint]), (u.GetMenuState, C.c_uint, [V, C.c_uint, C.c_uint]), (u.GetSubMenu, V, [V, I]), (u.GetClipboardData, V, [C.c_uint]), (u.OpenClipboard, I, [V]), (u.SetClipboardData, V, [C.c_uint, V]),
                (k32.GlobalLock, V, [V]), (k32.GlobalUnlock, I, [V]), (k32.GlobalAlloc, V, [C.c_uint, C.c_size_t])): f.restype, f.argtypes = r, a
u.SetProcessDpiAwarenessContext(V(-4))
class H(C.Structure): _fields_ = [('s', W.DWORD), ('w', W.LONG), ('h', W.LONG), ('p', W.WORD), ('b', W.WORD), ('c', W.DWORD), ('i', W.DWORD), ('x', W.LONG), ('y', W.LONG), ('u', W.DWORD), ('k', W.DWORD)]
part = sys.argv[1]; exe = pathlib.Path(__file__).parent.parent / 'target/release/SimpleMemo.exe'
out = pathlib.Path(sys.argv[2]).resolve() / f'{part}-{int(time.time())}'; out.mkdir(parents=True)
PW, NEW, MENU, X = '바다와 등대 2026', 'new', 'menu', 'close'
OK, CANCEL, YES, NO = 2, 2, 6, 7  # 단추가 하나뿐인 알림의 「확인」도 번호가 2다
bad = 0
def ok(n, c, more=''): global bad; bad += not c; print('통과' if c else '실패', n, '' if c else more, flush=True)
def until(f, sec=5):
    t = time.time()
    while time.time() - t < sec:
        if r := f(): return r
        time.sleep(0.02)
    return f()
def text(w): n = u.SendMessageW(w, 0xE, 0, None); b = C.create_unicode_buffer(n + 2); u.SendMessageW(w, 0xD, n + 1, C.cast(b, V)); return b.value.replace('\r\n', '\n').replace('\r', '\n')
def shot(w, name):
    r = W.RECT(); u.GetWindowRect(w, C.byref(r)); a, b = r.right - r.left, r.bottom - r.top
    s = u.GetWindowDC(w); d = g.CreateCompatibleDC(s); m = g.CreateCompatibleBitmap(s, a, b); g.SelectObject(d, m); u.PrintWindow(w, d, 2)
    h = H(40, a, -b, 1, 32); z = C.create_string_buffer(a * b * 4); g.GetDIBits(d, m, 0, b, z, C.byref(h), 0)
    Image.frombuffer('RGBA', (a, b), z.raw, 'raw', 'BGRA').convert('RGB').save(out / f'{name}.png')
def popups():
    w, v = None, []
    while w := u.FindWindowExW(None, w, '#32768', None): v += [w] * bool(u.IsWindowVisible(w))
    return v
def menu(pick=None, sub=None, name=None):
    """떠 있는 메뉴의 항목을 읽고 `pick` 을 글쇠로 고른다."""
    p = until(popups)[0]; time.sleep(0.15)
    def read(h):
        v = []
        for i in range(u.GetMenuItemCount(h)): b = C.create_unicode_buffer(200); u.GetMenuStringW(h, i, b, 200, 0x400); v.append((b.value.split('\t')[0], bool(u.GetMenuState(h, i, 0x400) & 8)))
        return v
    h = u.SendMessageW(p, 0x1E1, 0, None); items = read(h)
    if name: shot(p, name)
    def go(items, want):
        for t in [t for t, _ in items if t]:
            key(0x28)
            if t.startswith(want): return
        raise SystemExit(f'메뉴에 없음: {want} {items}')
    owner = App.at
    def key(c): u.PostMessageW(owner, 0x100, c, 0); time.sleep(0.03)
    if pick is None: key(0x1B); until(lambda: not popups()); return items
    go(items, pick)
    if sub is None: key(0x0D)
    else:
        i = next(i for i, t in enumerate(items) if t[0].startswith(pick)); inner = read(u.GetSubMenu(h, i)); key(0x27); until(lambda: len(popups()) > 1); time.sleep(0.1)
        if sub == '?':
            t = time.time()
            while popups():
                key(0x1B); time.sleep(0.05)
                if time.time() - t > 4: raise SystemExit(f'메뉴가 닫히지 않음: {len(popups())}개, 멈춤 {u.IsHungAppWindow(V(owner))}, 앞 창 {u.GetForegroundWindow()}, 주인 {owner}')
            return inner
        for t in [t for t, _ in inner if t]:
            if t.startswith(sub): break
            key(0x28)
        else: raise SystemExit(f'메뉴에 없음: {sub} {inner}')
        key(0x0D); items = inner
    time.sleep(0.2); return items
class App:
    at = None
    def __init__(s, dir, *args, **env): s.dir = out / dir; s.p = subprocess.Popen([exe, *args], env={**os.environ, 'SIMPLE_MEMO_DIR': str(s.dir), 'SIMPLE_MEMO_DRIVE': str(out / '드라이브'), **env})
    def wins(s, cls):
        w, v = None, []
        while w := u.FindWindowExW(None, w, cls, None):
            q = W.DWORD(); u.GetWindowThreadProcessId(w, C.byref(q))
            if q.value == s.p.pid and u.IsWindowVisible(w): v.append(w)
        return v
    def notes(s, n=1): until(lambda: len(s.wins('SimpleMemoNote')) >= n); time.sleep(0.1); return s.wins('SimpleMemoNote')
    def list(s): r = until(lambda: s.wins('SimpleMemoList')); time.sleep(0.15); return r[0] if r else None
    def click(s, w, what):
        r = W.RECT(); u.GetClientRect(w, C.byref(r)); z = u.GetDpiForWindow(w) / 96; k = lambda v: int(v * z); L = u.FindWindowExW(w, None, 'LISTBOX', None)
        x, y = {'new': (r.right - k(62), k(27)), 'menu': (r.right - k(26), k(27))}[what] if L else {'new': (k(18), k(16)), 'list': (k(50), k(16)), 'close': (r.right - k(18), k(16)), 'menu': (r.right - k(50), k(16)), 'lock': (r.right - k(82), k(16)), 'body': (r.right // 2, r.bottom // 2)}[what]
        App.at = w; l = y << 16 | x; u.PostMessageW(w, 0x201, 1, l); u.PostMessageW(w, 0x202, 0, l); time.sleep(0.15)
    def pick(s, w, item, sub=None, name=None): s.click(w, MENU); return menu(item, sub, name)
    def said(s, answer, sec=6):
        d = until(lambda: s.wins('#32770'), sec)
        if not d: return ''
        d = d[0]; time.sleep(0.05); c, v = None, []
        while c := u.FindWindowExW(d, c, 'Static', None): v.append(text(c))
        s.box = d; u.PostMessageW(d, 0x111, answer, 0); until(lambda: d not in s.wins('#32770')); time.sleep(0.05)
        return ''.join(v)
    def ask(s, *a, press=1, name=None):
        """비밀번호 창에 적는다. 창에 적힌 말을 돌려준다."""
        d = until(lambda: s.wins('SimpleMemoAsk'))
        if not d: return ''
        d = d[0]; time.sleep(0.1); say = text(u.FindWindowExW(d, None, 'STATIC', None))
        s.free = any(u.IsWindowEnabled(w) for w in s.wins('SimpleMemoNote') + s.wins('SimpleMemoList'))
        for i, t in enumerate(a): b = C.create_unicode_buffer(t); u.SendMessageW(u.GetDlgItem(d, 10 + i), 0xC, 0, C.cast(b, V))
        if name:
            shot(d, name); e = u.GetDlgItem(d, 10)
            if e: was = u.SendMessageW(e, 0xD2, 0, None); u.PostMessageW(d, 0x111, 3, 0); time.sleep(0.15); shot(d, name + ' 글자 보기'); s.eye = was and not u.SendMessageW(e, 0xD2, 0, None); u.PostMessageW(d, 0x111, 3, 0); time.sleep(0.1); s.eye = s.eye and u.SendMessageW(e, 0xD2, 0, None) == was
        u.PostMessageW(d, 0x111, press, 0); until(lambda: d not in s.wins('SimpleMemoAsk')); time.sleep(0.1); return say
    def saved(s):
        """마지막 저장이 끝날 때까지 기다린다."""
        f = s.dir / 'memo.dat'; t = f.stat().st_mtime_ns if f.exists() else 0; until(lambda: f.exists() and f.stat().st_mtime_ns != t, 3); time.sleep(0.05)
    def kill(s): s.p.kill(); s.p.wait()
    def quit(s, w): s.pick(w, '모두 저장하고 끝내기'); return s.done()
    def done(s):
        try: s.p.wait(8); return True
        except subprocess.TimeoutExpired: s.kill(); return False
def edit(w): return u.FindWindowExW(w, None, 'RICHEDIT50W', None)
def seen(w): return bool(u.IsWindowVisible(edit(w)))
def type_(w, t):
    for c in t: u.PostMessageW(edit(w), *((0x100, 13) if c == '\n' else (0x102, ord(c))), 0)  # 엔터는 글쇠를 누른 신호로
    time.sleep(0.1)
def rows(l): return u.SendMessageW(u.FindWindowExW(l, None, 'LISTBOX', None), 0x18B, 0, None)
def find(l, t): b = C.create_unicode_buffer(t); u.SendMessageW(u.FindWindowExW(l, None, 'EDIT', None), 0xC, 0, C.cast(b, V)); time.sleep(0.1)
def row(l, i, key): L = u.FindWindowExW(l, None, 'LISTBOX', None); App.at = l; u.SendMessageW(L, 0x186, i, None); u.PostMessageW(L, 0x100, key, 0); time.sleep(0.2)
def foot(l): r = W.RECT(); u.GetClientRect(l, C.byref(r)); p = (r.bottom - 12) << 16 | 60; u.PostMessageW(l, 0x201, 1, p); u.PostMessageW(l, 0x202, 0, p); time.sleep(0.3)
def bare(folder, *words):
    """파일에 글이 드러난 것이 있는가"""
    return [(p.name, x) for p in folder.rglob('*') if p.is_file() for x in words if x.encode() in (b := p.read_bytes()) or x.encode('utf-16le') in b]
def peek(a, w): a.click(w, MENU); return menu()
DEL, ENTER = 0x2E, 0x0D

if part == '기본':
    t = time.time(); a = App('자료'); n = a.notes()[0]; ok(f'빈 메모로 켜짐({time.time() - t:.2f}초)', seen(n) and text(edit(n)) == '')
    type_(n, '장보기\n사과와 우유'); a.saved(); ok('친 글', text(edit(n)) == '장보기\n사과와 우유', repr(text(edit(n))))
    ok('작업 표시줄 이름은 첫 글줄', text(n) == '장보기', text(n)); a.kill()
    a = App('자료'); n = a.notes()[0]; ok('강제로 꺼도 남음', text(edit(n)) == '장보기\n사과와 우유', repr(text(edit(n))))
    a.click(n, NEW); v = a.notes(2); m = next(w for w in v if w != n); type_(m, '두 번째 메모'); a.saved(); shot(n, '메모'); ok('새 메모', len(v) == 2 and text(edit(m)) == '두 번째 메모')
    items = a.pick(n, '색', '초록', name='메모 메뉴'); shot(n, '초록'); ok('종이 색도 바뀜', Image.open(out / '초록.png').getpixel((200, 200)) == (0x1E, 0x2A, 0x20), Image.open(out / '초록.png').getpixel((200, 200))); ok('색 바꾸기', [t for t, on in a.pick(n, '색', '?') if on] == ['초록'])
    a.pick(m, '다른 창보다 항상'); ok('항상 위에', u.GetWindowLongW(V(m), -20) & 8 != 0)
    r = W.RECT(); u.GetWindowRect(n, C.byref(r)); u.SetWindowPos(V(n), None, r.left - 60, r.top + 40, 420, 260, 4); u.PostMessageW(n, 0x232, 0, 0); a.saved(); u.GetWindowRect(n, C.byref(r)); was = (r.left, r.top, r.right, r.bottom)
    a.click(m, X); time.sleep(0.2); ok('닫으면 하나만 남음', a.wins('SimpleMemoNote') == [n])
    b = App('자료'); ok('두 번 켜면 앞선 것이 목록을 보임', b.done() and a.list() is not None); l = a.list(); ok('닫은 메모도 목록에 있음', rows(l) == 2, rows(l)); shot(l, '목록')
    # 고정: 목록의 압정, 메모 메뉴, 오른쪽 클릭 메뉴
    L = u.FindWindowExW(l, None, 'LISTBOX', None); z = u.GetDpiForWindow(l) / 96; R = W.RECT(); u.GetClientRect(L, C.byref(R)); at = lambda i, x: int((26 + 52 * i) * z) << 16 | int(x)
    u.PostMessageW(L, 0x200, 0, at(1, R.right - 18 * z)); time.sleep(0.15); u.PostMessageW(L, 0x200, 0, at(1, R.right - 18 * z)); shot(l, '압정 위'); u.PostMessageW(L, 0x201, 1, at(1, R.right - 18 * z)); u.PostMessageW(L, 0x202, 0, at(1, R.right - 18 * z)); time.sleep(0.2); shot(l, '고정')
    ok('압정을 누르면 고정', dict(peek(a, n))['목록 맨 위에 고정'])
    row(l, 0, ENTER); ok('고정한 것이 맨 위', len(a.notes()) == 1); a.pick(n, '목록 맨 위에 고정'); row(l, 0, ENTER); ok('풀면 새로 고친 것이 맨 위', len(a.notes(2)) == 2); m = next(w for w in a.notes(2) if w != n); a.click(m, X); a.pick(n, '목록 맨 위에 고정'); time.sleep(0.1)
    [u.PostMessageW(w, 0x200, 0, 40 << 16 | 60) for w in (L, l, n)]; time.sleep(1.5)
    def cpu(): v = [C.c_uint64() for _ in range(4)]; k32.GetProcessTimes(V(int(a.p._handle)), *map(C.byref, v)); return (v[2].value + v[3].value) / 1e7
    t = cpu(); time.sleep(1.5); t = cpu() - t; ok('마우스가 벗어난 뒤 쉼', t < 0.05, f'1.5초에 {t:.2f}초')
    find(l, '우유'); ok('찾기', rows(l) == 1); find(l, '없는 말'); ok('없는 말 찾기', rows(l) == 0); find(l, '')
    find(l, '두 번째'); row(l, 0, ENTER); m = next(w for w in a.notes(2) if w != n); ok('목록에서 다시 열기', text(edit(m)) == '두 번째 메모')
    row(l, 0, DEL); shot(l, '지운 직후'); ok('지우면 창이 닫히고 목록에 남음', a.wins('SimpleMemoNote') == [n] and rows(l) == 1); find(l, ''); shot(l, '지운 메모')
    find(l, '두 번째'); L = u.FindWindowExW(l, None, 'LISTBOX', None); row(l, 0, ENTER); menu('되살리기'); row(l, 0, ENTER); ok('되살리기', len(a.notes(2)) == 2)
    row(l, 0, DEL); row(l, 0, DEL); q = a.said(YES); time.sleep(0.2); ok('완전히 지우기는 물어봄', '되돌릴 수 없습니다' in q and rows(l) == 0, q); find(l, '')
    ok('자료 폴더에 글이 드러나지 않음', not bare(out / '자료', '장보기', '우유', '두 번째'), bare(out / '자료', '장보기', '우유', '두 번째'))
    items = a.pick(l, '새 메모', name='목록 메뉴'); e = next(w for w in a.notes(2) if w != n); a.click(e, X); time.sleep(0.2); ok('빈 메모는 닫으면 없어짐', rows(l) == 1, rows(l))
    u.PostMessageW(l, 0x10, 0, 0); time.sleep(0.2); ok('목록을 닫아도 메모가 있으면 켜져 있음', a.p.poll() is None); ok('끝내기', a.quit(n))
    a = App('자료', '/quiet'); n = a.notes()[0]; u.GetWindowRect(n, C.byref(r)); ok('곳과 크기를 기억', (r.left, r.top, r.right, r.bottom) == was, (was, r.left, r.top, r.right, r.bottom))
    s = subprocess.run(['powershell', '-NoProfile', '-c', f'(Get-Process -Id {a.p.pid}).PrivateMemorySize64/1MB'], capture_output=True, text=True).stdout.strip(); print('메모리(MB)', s)
    # 저장할 수 없을 때: 파일을 붙잡아 둔다.
    k32.CreateFileW.restype = V; h = k32.CreateFileW(str(out / '자료/memo.dat'), 0x80000000, 1, None, 3, 0, None); type_(n, '붙잡힌 동안 '); time.sleep(1.6); shot(n, '저장하지 못함'); k32.CloseHandle(V(h)); a.saved() if not until(lambda: False, 5.2) else None
    a.kill(); a = App('자료'); n = a.notes()[0]; ok('저장하지 못하면 다시 해 봄', '붙잡힌 동안' in text(edit(n)), text(edit(n)))
    h = k32.CreateFileW(str(out / '자료/memo.dat'), 0x80000000, 1, None, 3, 0, None); type_(n, '또 '); a.click(n, X); q = a.said(CANCEL); l = a.list(); time.sleep(0.2); shot(l, '저장하지 못한 채 닫음'); ok('저장하지 못한 채 닫다가 그만두면 목록이 나옴', '저장하지 못했습니다' in q and l is not None, q)
    k32.CloseHandle(V(h)); a.saved(); row(l, 0, ENTER); n = next(w for w in a.notes() if '또' in text(edit(w))); ok('그 글은 남아 있음', True); u.PostMessageW(l, 0x10, 0, 0); time.sleep(0.2)
    # 단축키: 글쇠 상태를 함께 바꾼다.
    me, it = k32.GetCurrentThreadId(), u.GetWindowThreadProcessId(n, None); u.AttachThreadInput(me, it, True); K = (C.c_ubyte * 256)(); K[0x11] = 0x80; u.SetKeyboardState(K)
    u.PostMessageW(edit(n), 0x100, 0x4E, 0); time.sleep(0.3); v = a.notes(2); ok('Ctrl+N', len(v) == 2, len(v)); e = next(w for w in v if w != n); u.PostMessageW(edit(e), 0x100, 0x57, 0); time.sleep(0.3); ok('Ctrl+W', a.wins('SimpleMemoNote') == [n])
    a.click(n, 'list'); l = a.list(); N = rows(l); row(l, 0, DEL); u.PostMessageW(u.FindWindowExW(l, None, 'LISTBOX', None), 0x100, 0x5A, 0); time.sleep(0.4); find(l, '붙잡힌'); ok('Ctrl+Z 로 되살림', rows(l) == 1 and len(a.notes()) == 1 and rows(l) <= N, rows(l)); find(l, ''); n = a.notes()[0]; u.PostMessageW(l, 0x10, 0, 0); time.sleep(0.2)
    K[0x11] = 0; u.SetKeyboardState(K); u.AttachThreadInput(me, it, False)
    a.click(n, 'list'); a.pick(a.list(), '정보'); w = until(lambda: a.wins('AppKitAbout')); time.sleep(0.2); ok('정보 창', bool(w)); shot(w[0], '정보'); u.PostMessageW(w[0], 0x10, 0, 0); time.sleep(0.2); u.PostMessageW(a.list(), 0x10, 0, 0); time.sleep(0.2)
    a.click(n, X); ok('마지막 창을 닫으면 끝남', a.done()); a = App('자료'); ok('모두 닫았으면 목록으로 켜짐', a.list() is not None and not a.wins('SimpleMemoNote')); u.PostMessageW(a.list(), 0x10, 0, 0); a.done()
    # 목록과 새 메모의 곳과 크기
    def rect(w): r = W.RECT(); u.GetWindowRect(w, C.byref(r)); return r.left, r.top, r.right, r.bottom
    def move(w, x, y, cx, cy): u.SetWindowPos(V(w), None, x, y, cx, cy, 4); u.PostMessageW(w, 0x232, 0, 0); time.sleep(0.1)
    a = App('자료'); l = a.list(); move(l, 130, 90, 610, 700); u.PostMessageW(l, 0x10, 0, 0); ok('목록만 닫아도 끝남', a.done()); a = App('자료'); l = a.list(); ok('목록이 놓은 곳과 크기로 켜짐', rect(l) == (130, 90, 740, 790), rect(l))
    move(l, 170, 60, 680, 640); a.saved(); a.kill(); a = App('자료'); l = a.list(); ok('강제로 꺼도 목록의 곳을 기억', rect(l) == (170, 60, 850, 700), rect(l))
    u.ShowWindow(V(l), 3); time.sleep(0.2); a.click(l, NEW); n = a.notes()[0]; type_(n, '크기 시험'); move(n, 300, 200, 520, 430); a.saved(); u.PostMessageW(l, 0x10, 0, 0); time.sleep(0.2); a.click(n, NEW); m = next(w for w in a.notes(2) if w != n); r = rect(m); ok('새 메모는 마지막에 조정한 크기로', (r[2] - r[0], r[3] - r[1]) == (520, 430), r); a.click(m, X)
    a.click(n, 'list'); u.ShowWindow(V(a.list()), 9); time.sleep(0.2); a.quit(n); a = App('자료'); n = a.notes()[0]; ok('메모도 놓은 곳과 크기로', rect(n) == (300, 200, 820, 630), rect(n)); a.click(n, 'list'); l = a.list(); ok('꽉 채운 크기는 기억하지 않음', rect(l) == (170, 60, 850, 700), rect(l))
    u.PostMessageW(l, 0x10, 0, 0); time.sleep(0.2); a.pick(n, '메모 지우기'); l = a.list(); shot(l, '마지막 메모를 지움'); ok('마지막 메모를 지우면 목록이 나옴', l is not None and a.p.poll() is None and not a.wins('SimpleMemoNote'))
    foot(l); ok('아래를 누르면 되살리고 창도 다시 나옴', [text(edit(w)) for w in a.notes()] == ['크기 시험']); a.pick(a.notes()[0], '메모 지우기'); time.sleep(0.2); u.PostMessageW(l, 0x10, 0, 0); ok('지운 뒤 목록을 닫으면 끝남', a.done())
    for i in range(4):      # 끝나는 중에 다시 켜도 사라지지 않고 기다렸다 켜진다
        a = App('빨리', '/list'); l = a.list(); u.PostMessageW(l, 0x10, 0, 0); until(lambda: not a.wins('SimpleMemoList')); b = App('빨리', '/list'); ok(f'끝내자마자 다시 켜기 {i + 1}', b.list() is not None, b.p.poll()); a.done(); u.PostMessageW(b.list(), 0x10, 0, 0); b.done()
    # 망가진 파일
    f = out / '자료/memo.dat'; b = bytearray(f.read_bytes()); b[-5] ^= 1; f.write_bytes(b); a = App('자료'); q = a.said(OK); ok('망가지면 앞선 것을 열고 알림', '지난번에 켰을 때' in q and [text(edit(w)) for w in a.notes()] == ['크기 시험'] and list((out / '자료').glob('memo.broken-*')), (q, [text(edit(w)) for w in a.notes()])); a.click(a.notes()[0], 'list'); ok('앞선 메모가 모두 있음', rows(a.list()) == 2, rows(a.list())); a.quit(a.notes()[0])
    (out / '남').mkdir(); (out / '남/memo.dat').write_bytes(b'hello'); a = App('남'); q = a.said(OK); ok('열 수 없으면 건드리지 않음', '건드리지 않았습니다' in q and a.done() and (out / '남/memo.dat').read_bytes() == b'hello', q)

if part == '비밀':
    a = App('자료'); n = a.notes()[0]; type_(n, '금고 번호 4821'); a.saved(); a.pick(n, '비밀 메모로 바꾸기')
    q = a.ask('세글자', '세글자', name='비밀번호 정하기'); ok('묻는 동안 다른 창은 막힘', not a.free); ok('비밀번호의 글자 보기와 가리기', a.eye); q2 = a.ask(PW, PW + 'x'); q3 = a.ask(PW, PW); time.sleep(0.8)
    ok('비밀번호 정하기', '종이에 적어' in q and '너무 짧습니다' in q2 and '서로 다릅니다' in q3, (q, q2, q3)); ok('작업 표시줄에 글이 안 보임', text(n) == '비밀 메모', text(n)); shot(n, '비밀 메모')
    (out / '앞선').mkdir(); (out / '앞선/memo.dat').write_bytes((a.dir / 'memo.prev').read_bytes()); p = App('앞선'); ok('앞선 사본에서도 비밀 메모는 잠겨 있음', not seen(p.notes()[0]) and text(p.notes()[0]) == '비밀 메모'); p.kill()
    a.click(n, 'lock'); shot(n, '잠김'); ok('잠그면 창에 글이 없음', not seen(n) and text(edit(n)) == '', repr(text(edit(n))))
    a.click(n, 'list'); l = a.list(); shot(l, '잠긴 목록'); find(l, '금고'); ok('잠긴 메모는 찾아지지 않음', rows(l) == 0); find(l, '')
    a.click(n, 'body'); q = a.ask('틀린 비밀번호'); q = a.ask(PW); time.sleep(0.6); ok('틀리면 다시 묻고 맞으면 열림', '맞지 않습니다' in q and text(edit(n)) == '금고 번호 4821' and seen(n), (q, text(edit(n))))
    a.click(n, 'lock'); a.click(n, 'body'); a.ask(press=2); ok('그만두면 잠긴 채', not seen(n)); a.kill()
    ok('파일에 글이 드러나지 않음', not bare(out / '자료', '금고', '4821', PW), bare(out / '자료', '금고', '4821', PW))
    a = App('자료', SIMPLE_MEMO_LOCK='4'); n = a.notes()[0]; ok('다시 켜면 잠겨 있음', not seen(n)); a.click(n, 'body'); a.ask(PW); until(lambda: seen(n)); type_(n, '새 줄 '); t = time.time(); until(lambda: not seen(n), 8); ok(f'쓰지 않으면 저절로 잠김({time.time() - t:.1f}초)', not seen(n))
    a.click(n, 'body'); a.ask(PW); until(lambda: seen(n)); ok('저절로 잠겨도 친 글이 남음', text(edit(n)) == '새 줄 금고 번호 4821', text(edit(n))); a.kill()
    a = App('자료'); n = a.notes()[0]; a.click(n, 'body'); a.ask(PW); until(lambda: seen(n))
    m = until(lambda: u.FindWindowExW(None, None, 'SimpleMemoMain', str(a.dir))); u.PostMessageW(m, 0x2B1, 7, 0); time.sleep(0.2); ok('윈도를 잠그면 함께 잠김', not seen(n)); a.click(n, 'body'); a.ask(PW); until(lambda: seen(n))
    # 클립보드
    u.OpenClipboard(None); kinds, f = [], 0
    while f := u.EnumClipboardFormats(f): kinds.append(f)
    old = None
    if 13 in kinds: h = u.GetClipboardData(13); old = C.wstring_at(k32.GlobalLock(h)); k32.GlobalUnlock(h)
    u.CloseClipboard(); hide = u.RegisterClipboardFormatW('ExcludeClipboardContentFromMonitorProcessing'); plain = {1, 7, 13, 16, u.RegisterClipboardFormatW('Ole Private Data'), u.RegisterClipboardFormatW('DataObject')}
    if set(kinds) - plain: print('건너뜀 클립보드에 글이 아닌 것이 있어 복사 시험을 하지 않음')
    else:
        u.SendMessageW(edit(n), 0xB1, 0, V(3)); u.SendMessageW(edit(n), 0x301, 0, None); u.OpenClipboard(None); h = u.GetClipboardData(13); got = C.wstring_at(k32.GlobalLock(h)); k32.GlobalUnlock(h); mark = u.IsClipboardFormatAvailable(hide)
        u.EmptyClipboard()
        if old is not None: b = old.encode('utf-16le') + b'\0\0'; h = k32.GlobalAlloc(2, len(b)); C.memmove(k32.GlobalLock(h), b, len(b)); k32.GlobalUnlock(h); u.SetClipboardData(13, h)
        u.CloseClipboard(); ok('비밀 메모에서 복사하면 클립보드 기록에 남지 않는 표시', got == '새 줄' and mark, (got, mark))
    a.pick(n, '모든 메모'); l = a.list(); a.pick(l, '비밀번호 바꾸기'); a.ask('틀림', '7702', '7702'); q = a.ask(PW, '7702', '7702'); q2 = a.said(OK); ok('비밀번호 바꾸기', '지금 비밀번호가' in q and '바꿨습니다' in q2, (q, q2))
    a.click(n, 'lock'); a.click(n, 'body'); a.ask(PW); q = a.ask('7702'); time.sleep(0.5); ok('새 비밀번호로만 열림', '맞지 않습니다' in q and seen(n), q)
    a.pick(n, '보통 메모로 바꾸기'); time.sleep(0.2); ok('보통 메모로', text(n).startswith('새 줄'), text(n)); a.quit(l)

if part == '백업':
    (out / '드라이브').mkdir(); (out / '드라이브2').mkdir(); D = out / '드라이브/심플메모 백업'; a = App('자료', SIMPLE_MEMO_BACKUP='3', SIMPLE_MEMO_DRIVE=f"{out / '드라이브'};{out / '드라이브2'}"); n = a.notes()[0]; type_(n, '백업할 메모'); a.saved()
    it = a.pick(n, '드라이브 백업: 꺼짐', '?'); ok('처음에는 꺼져 있음', it[0] == ('켜기', False) and not D.exists(), it)
    a.pick(n, '드라이브 백업', '켜기'); d = until(lambda: a.wins('SimpleMemoAsk'))[0]; time.sleep(0.1); names = [text(u.GetDlgItem(d, 100 + i)) for i in range(3)]; ok('드라이브마다 단추가 있음', names[0] != '' and names[1] != '' and names[2].startswith('다른 폴더'), names); a.ask(press=2); ok('그만두면 꺼진 채', not D.exists() and a.pick(n, '드라이브 백업', '?')[0] == ('켜기', False))
    a.pick(n, '드라이브 백업', '켜기'); a.ask(press=101); a.ask(press=2); q = a.said(OK); ok('비밀번호를 그만두면 켜지 않았다고 알림', '켜지 않았습니다' in q and not list(out.glob('드라이브*/심플*')), q)
    a.pick(n, '드라이브 백업', '켜기'); a.ask(press=102); d = until(lambda: a.wins('#32770')); ok('다른 폴더 고르는 창', bool(d)); time.sleep(1); u.PostMessageW(d[0], 0x111, 2, 0); until(lambda: not a.wins('#32770')); time.sleep(0.2)
    a.pick(n, '드라이브 백업', '켜기'); q2 = a.ask(press=100, name='어디에 둘까'); q = a.ask(PW, PW, name='백업 비밀번호'); q3 = a.said(OK, 15); one = list(D.glob('*.smemo')); ok('메모 메뉴에서 켜기', '다른 컴퓨터에서' in q and '어디에 둘까요' in q2 and str(D) in q and '첫 백업' in q3 and len(one) == 1, (q, q2, q3, one))
    ok('백업에 글이 드러나지 않음', not bare(D, '백업할')); it = a.pick(n, '드라이브 백업: 켜짐', '?'); ok('켜짐 표시', it[0] == ('켜기', True), it)
    t = one[0].stat().st_mtime_ns; time.sleep(1); type_(n, '고침 '); ok('고치면 저절로 백업', until(lambda: one[0].stat().st_mtime_ns != t, 8)); ok('같은 날은 하나', len(list(D.glob('*'))) == 1); time.sleep(0.5)
    a.pick(n, '드라이브 백업', '켜기'); q = a.said(OK); t = one[0].stat().st_mtime_ns; type_(n, '끈 뒤 '); time.sleep(5); ok('끄면 이 컴퓨터에만 저장', '이 컴퓨터에만 저장' in q and one[0].stat().st_mtime_ns == t, q)
    a.click(n, 'list'); l = a.list(); shot(l, '백업 끔'); ok('끝내기(끈 채)', a.quit(n) and one[0].stat().st_mtime_ns == t); a = App('자료', SIMPLE_MEMO_BACKUP='3'); n = a.notes()[0]; ok('다시 켜도 꺼진 채', a.pick(n, '드라이브 백업', '?')[0] == ('켜기', False))
    a.pick(n, '드라이브 백업', '켜기'); q = a.said(OK, 15); ok('다시 켜면 폴더를 기억', '백업했습니다' in q and one[0].stat().st_mtime_ns != t, q); a.click(n, 'list'); l = a.list(); shot(l, '백업 켬')
    a.click(n, NEW); m = next(w for w in a.notes(2) if w != n); type_(m, '비밀 하나'); a.pick(m, '비밀 메모로 바꾸기'); a.ask(PW); time.sleep(0.7); ok('끝낼 때도 백업', (t := one[0].stat().st_mtime_ns) and a.quit(n) and one[0].stat().st_mtime_ns != t)
    # 드라이브가 꺼졌을 때
    (out / '드라이브').rename(out / '꺼짐'); a = App('자료', SIMPLE_MEMO_BACKUP='2'); n = next(w for w in a.notes(2) if seen(w)); type_(n, '꺼진 동안 '); time.sleep(3.5); a.click(n, 'list'); l = a.list(); shot(l, '드라이브 꺼짐'); ok('드라이브가 없으면 폴더를 만들지 않음', not (out / '드라이브').exists())
    (out / '꺼짐').rename(out / '드라이브'); t = one[0].stat().st_mtime_ns; ok('돌아오면 저절로 백업', until(lambda: one[0].stat().st_mtime_ns != t, 8)); time.sleep(0.3)
    a.pick(l, '드라이브 백업', '옛 백업 모두'); q = a.said(YES); q2 = a.said(OK, 15); left = list(D.glob('*')); ok('옛 백업 지우고 새로', '1개를 모두' in q and '새로 하나' in q2 and len(left) == 1 and left[0] != one[0], (q, q2, left)); ok('끝내기', a.quit(n))
    # 다른 컴퓨터에서 되찾기: 빈 자료 폴더
    a = App('새 컴퓨터'); n = a.notes()[0]; a.pick(n, '드라이브 백업', '백업에서 되찾기'); d = until(lambda: a.wins('#32770')); time.sleep(1.2); found = []
    P = C.WINFUNCTYPE(I, V, V)
    def each(h, _): b = C.create_unicode_buffer(60); u.GetClassNameW(V(h), b, 60); found.append(h) if b.value == 'Edit' and u.IsWindowVisible(h) else None; return 1
    u.EnumChildWindows(V(d[0]), P(each), 0); b = C.create_unicode_buffer(str(left[0])); u.SendMessageW(found[-1], 0xC, 0, C.cast(b, V)); u.PostMessageW(d[0], 0x111, 1, 0)
    q = a.ask('틀린 비밀번호'); q = a.ask(PW, name='되찾기'); q2 = a.said(OK); l = a.list(); ok('새 컴퓨터에서 되찾기', '맞지 않습니다' in q and '메모 2개를 되찾았습니다' in q2 and rows(l) >= 2, (q, q2, rows(l))); shot(l, '되찾은 목록')
    find(l, '백업할'); row(l, 0, ENTER); w = next(w for w in a.notes(1) if '백업할' in text(edit(w))); ok('되찾은 글', text(edit(w)) == '꺼진 동안 백업할 메모고침 끈 뒤 ', text(edit(w))); find(l, '비밀 하나'); ok('비밀 메모도 되찾음', rows(l) == 1); ok('되찾은 곳의 백업은 꺼져 있음', a.pick(w, '드라이브 백업', '?')[0] == ('켜기', False)); a.quit(l)
    # 윈도 계정이 바뀐 것처럼, 윈도 상자가 없는 파일로 켠다.
    (out / '새 계정').mkdir(); (out / '새 계정/memo.dat').write_bytes(left[0].read_bytes()); a = App('새 계정'); q = a.ask(PW); ok('계정이 바뀌면 비밀번호로 열림', '계정이 바뀌어' in q and until(lambda: a.wins('SimpleMemoNote') or a.wins('SimpleMemoList')), q); a.kill()

if part == '영어':
    hangul = lambda s: re.findall('[가-힣]+', s)
    def fits(d):
        """단추의 글이 단추 안에 들어가는가"""
        bad, c = [], None
        while c := u.FindWindowExW(d, c, 'Button', None):
            t, R, K = text(c), W.RECT(), W.RECT(); u.GetClientRect(c, C.byref(R)); dc = u.GetWindowDC(c); old = g.SelectObject(dc, u.SendMessageW(c, 0x31, 0, None)); u.DrawTextW(V(dc), t, -1, C.byref(K), 0x420); g.SelectObject(dc, old); u.ReleaseDC(V(c), V(dc))
            if K.right > R.right - 12: bad.append(t)
        return bad
    E = dict(APPKIT_LANG='en', SIMPLE_MEMO_DRIVE=str(out / 'Drive')); (out / 'Drive').mkdir(); D = out / 'Drive/Simple Memo Backup'
    a = App('data', **E); n = a.notes()[0]; type_(n, 'Shopping\nApples and milk'); a.saved(); shot(n, '메모'); items = a.pick(n, 'Always on top', name='메모 메뉴'); ok('메모 메뉴에 한글이 없음', not hangul(str(items)), items)
    ok('색 이름', a.pick(n, 'Color', '?')[0][0] == 'Yellow'); a.click(n, 'list'); l = a.list(); ok('목록 이름', text(l) == 'Simple Memo', text(l)); items = a.pick(l, 'New note', name='목록 메뉴'); ok('목록 메뉴의 한글은 언어 바꾸기뿐', hangul(str(items)) == ['한국어'], items); m = next(w for w in a.notes(2) if w != n); type_(m, 'Gone soon'); a.saved(); find(l, 'Gone'); row(l, 0, DEL); find(l, ''); shot(l, '목록')
    row(l, 1, ENTER); menu('Delete for good'); q = a.said(NO); ok('완전히 지우기 물음', 'cannot be undone' in q and not hangul(q), q); shot(l, '지운 메모')
    a.pick(n, 'Backup: off', 'On'); d = until(lambda: a.wins('SimpleMemoAsk'))[0]; ok('드라이브 고르는 창의 단추', not fits(d), fits(d)); q = a.ask(press=100, name='어디에'); d = until(lambda: a.wins('SimpleMemoAsk'))[0]; ok('비밀번호 창의 단추', not fits(d), fits(d))
    q2 = a.ask('1234', '1234', name='비밀번호'); q3 = a.said(NO); q4 = a.ask(PW, PW); q5 = a.said(OK, 15); f = list(D.glob('*')); ok('짧은 비밀번호로 백업하려 하면 묻고, 그만두면 다시 적음', 'password is short' in q3 and 'Write it down' in q4, (q3, q4)); ok('영어 이름의 백업', len(f) == 1 and f[0].name.startswith('Simple Memo 20') and 'first backup' in q5, (f, q5)); ok('묻는 글에 한글이 없음', not hangul(q + q3 + q4.replace(str(out), '') + q5.replace(str(out), '') + q2.replace(str(out), '')), (q, q2, q3, q4, q5))
    a.pick(n, 'Make it a secret'); time.sleep(0.5); a.click(n, 'lock'); shot(n, '잠김'); ok('비밀 메모 이름', text(n) == 'Secret note', text(n)); shot(l, '잠긴 목록'); a.click(n, 'body'); q = a.ask('bad'); q = a.ask(PW); ok('틀린 비밀번호', 'Wrong password' in q, q); time.sleep(0.5)
    a.pick(l, 'Change password'); q = a.ask(PW, '7702', '7702', name='바꾸기'); q2 = a.said(NO); q = a.ask(PW, '7702', '7702'); q2 = a.said(YES); q3 = a.said(OK, 15); ok('백업을 켠 채 짧은 것으로 바꿀 때도 묻고, 그래도 하면 바뀜', 'password is short' in q2 and 'new backup was made' in q3, (q2, q3))
    a.pick(l, '한국어'); time.sleep(0.3); ok('누르면 한국어', text(l) == '심플메모' and text(n) != 'Secret note', (text(l), text(n))); shot(l, '한국어로'); items = a.pick(l, '새 메모'); ok('메뉴도 한국어', 'English' in str(items) and '정보' in str(items), items); m = next(w for w in a.notes(2) if w != n); type_(m, '바꾼 뒤'); ok('끝내기', a.quit(l)); S = (out / 'data/설정.txt').read_text('utf8'); ok('고른 말을 적음', '언어=ko' in S, S)
    f = sorted(p.name[:5] for p in D.glob('*')); ok('말을 바꿔 백업해도 앞의 것이 남음', f == ['Simpl', '심플메모 '], f); del E['APPKIT_LANG']; a = App('data', **E); l = a.list() if a.wins('SimpleMemoList') else None; n = a.notes()[0]; a.pick(n, '드라이브 백업', '옛 백업 모두'); q = a.said(YES); q2 = a.said(OK, 15); ok('두 이름의 백업을 모두 알아봄', '2개를 모두' in q and len(list(D.glob('*'))) == 1, (q, q2, list(D.glob('*')))); ok('다시 켜도 한국어', not text(n).startswith('Secret'), text(n)); a.quit(n)
print('사진', out); sys.exit(bad > 0)
