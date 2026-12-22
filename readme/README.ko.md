# Argus Nexus

**빠르고 현대적이며 정보가 풍부한 Windows 작업 관리자**

Argus 0.8.0을 기반으로 **worlt**가 독립적으로 유지 관리하는 프로젝트입니다.

[简体中文](../README.md) · [繁體中文](README.zh-TW.md) · [English](README.en.md) · [Español](README.es.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · **한국어** · [Français](README.fr.md) · [Русский](README.ru.md)

[Nexus 기능](#argus-nexus-기능) · [Argus upstream](https://github.com/Ray-lea/Argus) · [다운로드](#다운로드) · [문서](#문서) · [웹사이트](https://argus-nexus-silk.vercel.app)

## Argus Nexus 기능

### 초경량 백그라운드 모드

주 창을 숨기면 화면 리소스를 해제하면서 활성화된 백그라운드 모니터링은 계속 유지합니다.

### 데이터 가져오기와 기록 스냅샷

설정을 미리 보고 선택한 뒤 가져올 수 있습니다. 원본 파일은 변경되지 않으며 가져오기를 되돌릴 수 있습니다.

### 작업 표시줄 모니터

작업 표시줄 모니터에 **전력**과 **충전 전력**을 표시합니다. 충전은 양수이고 방전은 음수입니다.

### 파일 사용 프로세스 검색 강화

Argus 0.8.0에서도 파일이나 폴더를 창에 끌어다 놓아 사용 중인 프로세스를 찾을 수 있었습니다. Nexus는 페이지 바 버튼, Ctrl+L, 다양한 형식의 경로 입력과 확인 후 여러 프로세스 일괄 종료를 추가합니다.

### 경로 입력 형식

경로 입력란은 다음과 같은 일반 형식을 지원합니다. 환경 변수는 먼저 확장되며, 확장된 경로는 절대 경로여야 합니다.

| 형식 | 예시 |
| --- | --- |
| Windows 절대 경로 | `D:\Projects\demo.txt` |
| 파일 탐색기에서 복사한 따옴표 포함 경로 | `"D:\Projects\demo file.txt"` |
| `file:` URL | `file:///D:/Projects/My%20Files/demo.txt` |
| 환경 변수 | `%USERPROFILE%\Downloads\demo.zip` |
| 슬래시 | `D:/Projects/demo.txt` |
| 연속된 역슬래시 | `D:\\Projects\\demo.txt` |
| UNC 네트워크 경로 | `\\server\share\demo.txt` |

상대 경로는 거부됩니다.

## Argus upstream

프로세스, 성능, 기록, 파일 잠금, 서비스, 시작 프로그램, 연결 및 하드웨어 정보는 [Ray-lea/Argus](https://github.com/Ray-lea/Argus)에서 상속됩니다.

## 다운로드

[GitHub Releases](https://github.com/worlt/argus-nexus/releases/latest)에서 설치 프로그램과 포터블 버전을 받을 수 있습니다.

## 문서

빠른 시작, 하드웨어, 개발, 아키텍처 및 알려진 문제를 다룹니다.

## 시스템 요구 사항

DirectX 11을 지원하는 그래픽 장치와 드라이버가 있는 Windows 10 22H2 이상, x64 또는 ARM64. [하드웨어 및 시스템 지원](../docs/guide/hardware-data.md)을 참조하세요.

## 라이선스

Argus Nexus는 [AGPL-3.0-or-later](../LICENSE)로 배포됩니다. 출처와 저작권은 [NOTICE.md](../NOTICE.md)에 있습니다.
