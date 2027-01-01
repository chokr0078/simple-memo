# 심플메모 (Simple Memo)

치면 저절로 저장되는 윈도용 메모입니다. 디스크에는 암호화된 것만 남깁니다. 광고도, 계정도 없습니다.

- 저장 단추가 없습니다. 글을 치면 1초 안에 저장합니다. 프로그램이 갑자기 꺼져도 남습니다.
- 메모 파일은 암호화되어 있어, 파일만 가져가서는 읽지 못합니다.
- 비밀 메모는 비밀번호를 넣어야 열립니다. 10분 동안 쓰지 않거나 윈도를 잠그면 다시 잠깁니다.
- 모든 메모를 한 창에서 찾고, 자주 보는 것은 맨 위에 고정합니다.
- 원하면 구글 드라이브나 다른 폴더에 날마다 백업합니다. 처음에는 꺼져 있습니다.
- 윈도 화면 언어가 한국어면 한국어로, 아니면 영어로 나옵니다. 목록의 ⋯ 메뉴에서 직접 고를 수도 있습니다.

## 받기

[가장 새 버전 받기](https://github.com/chokr0078/simple-memo/releases/latest)

**English** — Simple Memo is a sticky-note program for Windows that saves as you type and writes only encrypted data to disk. Secret notes need a password and lock themselves after 10 minutes. You can search every note in one window, pin the ones you use often, and turn on a daily password-locked backup to Google Drive or any folder. No ads, no account. The program is in English unless Windows is in Korean.

## 쓰는 법

설치는 없습니다. 압축을 풀어 원하는 곳에 두고 `SimpleMemo.exe` 를 실행하세요.

| 하는 일 | 방법 |
|---|---|
| 새 메모 | 왼쪽 위의 +, Ctrl+N |
| 모든 메모 보기, 찾기 | 왼쪽 위의 목록 단추, Ctrl+F |
| 메모 창 닫기 | ×, Ctrl+W. 메모는 목록에 남습니다 |
| 색, 항상 위에, 비밀 메모로 바꾸기 | 메모의 ⋯ |
| 비밀 메모 모두 잠그기 | 자물쇠 단추, Ctrl+L |
| 글자 크기 | Ctrl+휠, Ctrl 과 + − |
| 메모 지우기 | 메모의 ⋯, 목록에서 Del. 바로 Ctrl+Z 를 누르면 되살립니다 |
| 맨 위에 고정 | 목록의 압정 |
| 비밀번호, 백업, 윈도와 함께 켜기, 끝내기 | 목록의 ⋯ |

지운 메모는 목록 아래에 30일 동안 남아 있고, 오른쪽 클릭으로 되살리거나 완전히 지웁니다.

## 비밀번호

비밀번호 하나로 비밀 메모와 백업을 함께 엽니다. 네 글자부터 되지만, 백업을 켠다면 여덟 글자가 넘는 것을 권합니다.

**비밀번호를 잃으면 비밀 메모와 백업을 아무도 열 수 없습니다.** 되찾는 방법은 없습니다. 종이에 적어 안전한 곳에 두세요.

## 무엇을 지켜 주고 무엇은 못 지켜 주나

- 메모 파일은 윈도 계정으로 잠급니다. 다른 사람이 파일이나 디스크만 가져가면 읽지 못합니다.
- 같은 윈도 계정으로 켜 둔 컴퓨터 앞에 앉은 사람은 보통 메모를 볼 수 있습니다. 가려야 하는 것은 비밀 메모로 바꾸세요.
- 컴퓨터에 들어온 악성 프로그램은 막지 못합니다. 화면에 열어 둔 글이나 치는 글은 읽힐 수 있습니다.
- 암호는 직접 만들지 않고 널리 쓰이는 것을 썼습니다. 글은 XChaCha20-Poly1305 로 잠그고, 비밀번호에서 열쇠를 뽑는 데는 Argon2id, 윈도 계정으로 잠그는 데는 DPAPI 를 씁니다. 바깥 전문가의 점검을 받은 프로그램은 아닙니다.

## 백업

⋯ 메뉴의 「드라이브 백업」에서 켭니다. 메모가 바뀐 날마다 비밀번호로 잠근 파일을 하나씩 두고, 최근 7일과 그 앞의 4주, 12개월 것만 남깁니다. 드라이브로 올리는 일은 구글 드라이브 앱이 합니다.

다른 컴퓨터에서는 「백업에서 되찾기」로 그 파일을 고르고 비밀번호를 적으면 됩니다. 지금 있는 메모는 지워지지 않고 백업의 메모가 더해집니다.

**윈도를 새로 깔거나 컴퓨터를 바꾸기 전에는 꼭 백업을 만드세요.** 메모 파일은 그 윈도 계정에 묶여 있어, 비밀번호 없이 쓰던 파일은 다른 곳으로 옮겨도 열리지 않습니다.

## 저장하는 곳과 지우는 법

메모는 `%APPDATA%\SimpleMemo` 에 있습니다. 같은 폴더의 `설정.txt` 에는 고른 언어와 새 버전 확인에 쓰는 것만 적습니다.

지울 때는 「윈도를 켤 때 함께 켜기」를 켜 두었으면 먼저 끄고, 「모두 저장하고 끝내기」를 누른 뒤 프로그램 폴더를 지웁니다. 메모까지 지우려면 `%APPDATA%\SimpleMemo` 폴더도 지웁니다.

## 정보와 새 버전

목록의 ⋯ 메뉴 「정보」에 버전과 라이선스가 나옵니다. 하루에 한 번 깃허브에 접속해 새 버전이 있는지 봅니다. 보내는 정보는 프로그램 이름뿐이고, 「정보」에서 끌 수 있습니다. 새 버전은 알리기만 하며, 「받아서 바꾸기」를 누를 때만 받습니다. 메모는 어디에도 보내지 않습니다.

## 백신이 경고할 때

1.0.0 판의 파일을 여러 백신으로 검사하는 [VirusTotal](https://www.virustotal.com)에 올린 결과입니다(2027년 1월 1일 확인).

`SimpleMemo.exe`는 백신 69곳 가운데 **64곳이 정상으로 판단했고, Google, Ikarus, Microsoft, SecureAge, Trapmine 다섯 곳만 경고했습니다.**

**이런 경고는 잘못된 것(오탐)입니다.** 바이러스나 정보를 빼내는 기능은 없습니다.

- **Microsoft**의 경고 이름은 `Trojan:Win32/Wacatac.B!ml`, **Trapmine**의 경고 이름은 `Suspicious.low.ml.score`입니다. `ml`은 기계 학습(machine learning)을 뜻합니다. 파일의 특징만 보고 짐작한 결과라는 표시입니다.
- **Google**은 `Detected`, **SecureAge**는 `Malicious`라고만 적고 이유를 밝히지 않았습니다.
- **Ikarus**의 `Trojan.Win64.Agent`는 특정 바이러스가 아니라 종류를 정하지 못한 것을 넓게 부르는 이름입니다.
- 윈도 11에 든 Microsoft Defender로 직접 검사했을 때는 걸리지 않았습니다. 그래도 컴퓨터에 따라 윈도가 받는 것을 막을 수 있습니다.
- 개인이 만든 새 프로그램이라 받은 사람이 적고, 만든 곳을 증명하는 유료 전자 서명이 없습니다. 짐작으로 검사하는 백신은 이런 파일을 의심하곤 합니다.
- 소스 코드를 모두 공개하니 무엇을 하는 프로그램인지 누구나 확인할 수 있습니다.
- 이 저장소의 [Releases](https://github.com/chokr0078/simple-memo/releases) 와 [연장통(= 툴박스)](https://tools.chokyoungrae.com/)에서 받은 파일에만 해당하는 말입니다. 다른 곳에서 받았다면 지우고 다시 받으세요. 백신은 끄지 마세요.

**Antivirus warnings** — Results for version 1.0.0 on [VirusTotal](https://www.virustotal.com), checked on January 1, 2027. `SimpleMemo.exe`: **64 of 69 engines found nothing. Only Google, Ikarus, Microsoft, SecureAge and Trapmine gave a warning.** **Such a warning is a false alarm.** The program contains no virus and nothing that steals your information. **Microsoft** reported `Trojan:Win32/Wacatac.B!ml` and **Trapmine** reported `Suspicious.low.ml.score`. The `ml` stands for machine learning. It means the result is a guess based on what the file looks like. **Google** reported only `Detected` and **SecureAge** only `Malicious`, and neither gave a reason. **Ikarus** reported `Trojan.Win64.Agent`, a broad name that does not point to a specific virus. Microsoft Defender in Windows 11 found nothing when I scanned the file with it. Even so, Windows may block the download on some computers. It is a new program by one person, so few people have downloaded it, and it has no paid digital signature to prove who made it. Engines that rely on guesses often suspect such files. All of the source code is public, so anyone can check what the program does. This applies only to files from this repository's Releases page or the Toolbox (= Yeonjangtong) site. Please keep your antivirus on.

## 만들기

Rust 와 윈도 SDK 가 있으면 `python -X utf8 tools/build.py` 로 빌드합니다. 암호와 백업의 시험은 `cargo test --release`, 창 시험은 `python -X utf8 tests/memo_check.py <부분> <빈 폴더>` 입니다.

## 라이선스

MIT. 만든 사람은 Cho Kyoung Rae 입니다. 함께 든 부품의 라이선스는 `THIRD-PARTY.txt` 에 있습니다.
