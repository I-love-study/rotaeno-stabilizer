<img src="logo.png" align="right" width="92" alt="">

# Rotaeno Stabilizer

[简体中文](README.md) · [English](README.en.md) · [日本語](README.ja.md) · **한국어**

Rotaeno를 플레이하면서 휴대폰을 돌리면 녹화 영상 속 판정 영역도 같이 돌아갑니다. Rotaeno Stabilizer는 원본 녹화 영상의 네 모서리에 있는 회전 마커를 읽어 프레임마다 방향을 보정하고, 판정 영역의 방향을 일정하게 유지합니다.

[데스크톱 버전 다운로드](https://github.com/I-love-study/rotaeno-stabilizer/releases) · [웹 버전 (V2 기기 내 처리)](https://i-love-study.github.io/rotaeno-stabilizer/) · [고급 설정 (영어)](docs/guide.md) · [1.x에서 업그레이드](#1x에서-업그레이드)

## 출력 예시

| 기본 출력 | 곡의 커버 이미지를 배경으로 사용 |
| :---: | :---: |
| ![원형으로 자른 보정 화면](docs_image/normal.avif) | ![곡의 커버 이미지를 배경으로 사용한 보정 화면](docs_image/with_background.avif) |

미리보기는 [PIKASONIC](https://space.bilibili.com/262995951) feat. [兰音 Reine](https://space.bilibili.com/698029620)의 곡 [今天不是明天](https://www.bilibili.com/video/BV1pi4y1B7oz)을 사용한 1.x 데모 영상입니다. 재생하려면 애니메이션 AVIF를 지원하는 브라우저가 필요합니다. 아래 표는 2.x 데스크톱 버전과 CLI 기준입니다.

| 원하는 결과 | 데스크톱 버전 | 명령줄 |
| --- | --- | --- |
| 곡의 커버 이미지를 배경으로 사용 | 「커버 이미지」 선택 | `--cover jacket.png` |
| [원 바깥쪽 화면도 유지](docs_image/no_circle_crop.avif) | 「원형 자르기」 끄기 | `--no-circle-crop` |
| [16∶9로 자르지 않기](docs_image/no_auto_crop.avif) | 「자동 자르기 (16:9)」 끄기 | `--no-auto-crop` |
| [정사각형으로 만들기 위한 여백 생략](docs_image/no_display_all.avif) | 「전체 표시」 끄기 | `--no-display-all` |
| Premiere Pro나 DaVinci Resolve에서 배경을 바꿀 때 쓸 마스크 내보내기 | 「출력 영상」과 「마스크 영상」 모두 지정 | `-o video.mp4 --mask mask.mp4` |

곡의 커버 이미지는 [Rotaeno 중국어 위키](https://wiki.rotaeno.cn/)의 곡별 페이지에서 찾을 수 있습니다.

## 처음 사용하기

1. **녹화하기 전에** Rotaeno에서 V2 녹화 모드를 켭니다. 네 모서리의 마커가 잘리지 않은 원본 녹화 영상을 사용하세요.
2. [FFmpeg](https://ffmpeg.org/download.html)를 설치하고 `ffmpeg`와 `ffprobe`가 있는 폴더를 `PATH`에 추가합니다. 새 터미널에서 `ffmpeg -version`과 `ffprobe -version`을 실행해 설치를 확인합니다.
3. [릴리스 목록](https://github.com/I-love-study/rotaeno-stabilizer/releases)의 2.x 버전에서 운영체제와 CPU 아키텍처에 맞는 **desktop** 압축 파일을 받아 풉니다. Windows는 `.zip`, Linux와 macOS는 `.tar.gz`를 선택하세요. 데스크톱 버전에는 Python이 필요 없으며, 기본값인 「레거시」 백엔드는 Vulkan 없이 동작합니다.
4. 프로그램을 열고 「입력 영상」을 선택한 다음 「출력 영상」의 저장 위치를 확인합니다. 곡의 커버 이미지를 배경으로 쓰려면 「커버 이미지」에서 선택합니다.
5. 「시작」을 누릅니다. 레거시 백엔드는 회전 각도를 분석한 뒤 영상을 인코딩합니다. 처리에 실패하면 「로그 펼치기」를 눌러 FFmpeg 오류를 확인하세요.

### 녹화 영상에 맞는 회전 모드 고르기

- **네 모서리에 V2 마커가 있는 영상**은 기본 설정으로 처리할 수 있습니다. GPU로 화면을 회전하려면 「처리 백엔드」에서 「Libplacebo」를 선택하세요. Vulkan과 `libplacebo` 필터를 지원하는 FFmpeg가 필요합니다.
- **이전 V1 녹화 영상**은 「회전 모드」를 「1」로 바꿉니다. 명령줄에서는 `--rotation-version 1`을 사용합니다.
- **모서리에 마커가 없는 영상**은 「레거시」에서 「시각 추적 (실험 기능)」을 사용해 볼 수 있습니다. 가운데의 마름모를 추적하므로 게임 화면을 영상 중앙에 배치하세요. 글자가 가려지면 화면 방향이 갑자기 90° 틀어질 수 있습니다.

## 명령줄

데스크톱 버전도 인수를 전달하면 CLI로 실행됩니다. 데스크톱 환경이 없다면 **cli** 압축 파일을 받아 풉니다. 아래 예시는 실행 파일 이름을 `rotaeno-stabilizer`로 지정하고 `PATH`에 등록했다고 가정합니다. PowerShell에서는 `.\rotaeno-stabilizer-cli-Windows-X64.exe`처럼 압축을 푼 실행 파일을 바로 실행할 수도 있습니다.

```sh
# 보정한 영상 내보내기
rotaeno-stabilizer -i recording.mp4 -o stable.mp4

# 영상과 마스크를 함께 내보내기
rotaeno-stabilizer -i recording.mp4 -o edit.mp4 --mask mask.mp4

# 곡의 커버 이미지를 배경으로 쓰고 원본 프레임의 타임스탬프 유지하기
rotaeno-stabilizer -i recording.mp4 -o cover.mp4 --cover jacket.png --vfr
```

FFmpeg 회전 명령만 내보내려면 `--cmd rotation.cmd`를 지정하고 `-o`와 `--mask`를 생략합니다. 모서리에 마커가 없는 영상은 `--backend legacy --rotation-version visual --vfr`로 시도해 볼 수 있습니다.

## 1.x에서 업그레이드

2.0에서는 데스크톱 버전과 명령줄 도구를 Rust로 다시 작성했습니다. 기존 Python 데스크톱 버전은 [v1.x 브랜치](https://github.com/I-love-study/rotaeno-stabilizer/tree/v1.x)에 있으며, [1.0.3 다운로드](https://github.com/I-love-study/rotaeno-stabilizer/releases/tag/v1.0.3)도 가능합니다.

스크립트로 녹화 영상을 일괄 처리한다면 입력 파일은 `-i`로 지정하고 `-bg` 또는 `--background-path`를 `--cover`로 바꾸세요. 새 처리 엔진을 Python에서 직접 호출하려면 [Python 바인딩](crates/python/README.md)을 참고하세요.

## 개발 및 관련 프로젝트

[빌드 및 테스트](CONTRIBUTING.md) · [변경 기록](CHANGELOG.md) · [라이선스](LICENSE)

- [Lawrenceeeeeeee/python_rotaeno_stabilizer](https://github.com/Lawrenceeeeeeee/python_rotaeno_stabilizer)
- [linnaea/obs-rotaeno-stabilizer](https://github.com/linnaea/obs-rotaeno-stabilizer)
