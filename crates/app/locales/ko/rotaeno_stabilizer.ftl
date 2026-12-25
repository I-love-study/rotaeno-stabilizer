app-title = Rotaeno Stabilizer
language = 언어

# GPUI 인터페이스
about-project = 프로젝트 정보
theme = 테마
encoding-mode = 인코딩 모드
bitrate-mode = 비트레이트
custom-mode = 추가 인수
bitrate = 비트레이트
extra-args = 추가 인수
select = 선택
pick-input = 입력 영상 선택
pick-cover = 커버 이미지 선택
picker-error = 파일 선택 창을 열 수 없습니다.
input-video = 입력 영상
cover-image = 커버 이미지
output-video = 출력 영상
mask-video = 마스크 영상
rotation-data = 회전 데이터
force-overwrite = 강제 덮어쓰기
start = 시작
implementation = 처리 백엔드
legacy = 레거시
pipeline = 파이프라인
libplacebo = Libplacebo
auto-crop = 자동 자르기 (16:9)
circle-crop = 원형 자르기
display-all = 전체 표시
type = 유형
codec = 코덱
note = 참고
frame-timing = 프레임률 모드
cfr-only = CFR만 지원
search-codecs = 코덱 검색…
fps = 프레임률
output-height = 출력 높이
rotation-version = 회전 모드
visual-rotation = 시각 추적 (실험 기능)
test-hardware = 테스트
processing-finished = 처리 완료
processing-failed = 처리 실패
progress-frames = { $current } / { $total } 프레임
ok = 확인
error-title = 오류
theme-settings = 테마 설정
appearance = 모양
system = 시스템 설정 따르기
light = 밝게
dark = 어둡게
system-accent = 시스템 강조 색상 사용
close = 닫기
author = 제작자: ILStudy
project-homepage = 프로젝트 홈페이지
accent-blue = 파란색
accent-purple = 보라색
accent-pink = 분홍색
accent-red = 빨간색
accent-orange = 주황색
accent-green = 초록색

# 코덱
encoder = 인코더
decoder = 디코더
hw-test-empty = 코덱 이름을 먼저 입력하세요.
hw-testing = 🔍 { $codec } 테스트 중…
hw-none = { $codec }에 사용할 수 있는 하드웨어 가속을 찾지 못했습니다.
hw-error = ❌ { $error }

# 하드웨어 정보 및 코덱 테스트 결과
codec-note = { $vendor } · { $format } { $kind }
vendor-nvidia = NVIDIA
vendor-intel = Intel
vendor-amd = AMD
vendor-apple = Apple
vendor-vaapi = VA-API
vendor-vulkan = Vulkan
vendor-microsoft = Microsoft
vendor-cpu = CPU
format-h264 = H.264/AVC
format-hevc = HEVC/H.265
format-av1 = AV1
format-vp9 = VP9
format-vp8 = VP8
format-mpeg2 = MPEG-2
format-mpeg4 = MPEG-4
format-mjpeg = MJPEG
format-vc1 = VC-1
format-prores = ProRes
format-other = 기타
kind-hw-encode = 하드웨어 인코딩
kind-hw-decode = 하드웨어 디코딩
kind-sw-encode = 소프트웨어 인코딩
kind-sw-decode = 소프트웨어 디코딩
codec-ok = ✓ 이 PC에서 { $codec } 사용 가능
codec-fail = ✗ 이 PC에서 { $codec } 사용 불가

# 처리
preprocessing = 전처리 중…
computing-rotation = 회전 정보 계산 중…
generating-video = 영상 생성 중…
generating-mask = 마스크 생성 중…
task-finished = 작업이 완료되었습니다.
processing = 처리 중…

# 상태
ready = 준비됨
running = 실행 중…
completed = 완료
error = 오류

# 오류
ffmpeg-not-found = FFmpeg를 찾을 수 없습니다. 먼저 FFmpeg를 설치하세요.
ffprobe-not-found = FFprobe를 찾을 수 없습니다. 먼저 FFmpeg를 설치하세요.
video-not-found = 입력 영상을 찾을 수 없습니다.
file-exists = 출력 파일이 이미 있습니다: { $path }
unknown-error = 오류가 발생했습니다: { $error }

# 경고
warning-title = 경고
warning-not-official = 이 프로그램은 공식 영상 안정화 도구가 아닙니다.
warning-understand = 확인
warning-leave = 종료
warning-file-exists = 다음 파일이 이미 있습니다. 덮어쓰시겠습니까?
warning-yes = 예
warning-no = 아니요
force-rewrite = 기존 파일을 바꾸려면 ‘강제 덮어쓰기’를 켜세요.

# CLI
enter-input-video = 입력 영상 경로를 입력하세요:
enter-output-video = 출력 영상 경로를 입력하세요 (건너뛰려면 비워 두세요):
enter-mask-path = 마스크 출력 경로를 입력하세요 (건너뛰려면 비워 두세요):
enter-cmd-path = 회전 데이터 경로를 입력하세요 (건너뛰려면 비워 두세요):
enter-rotation-version = 회전 모드 (1, 2, visual)：
enable-auto-crop = 16:9로 자동 자르기를 사용하시겠습니까?
enable-circle-crop = 원형 자르기를 사용하시겠습니까?
enable-display-all = 정사각형 영상을 출력하시겠습니까?
enter-height = 출력 높이를 입력하세요 (0은 자동):
enter-encoder = 인코더를 입력하세요 (비워 두면 자동 선택):
enter-bitrate = 비트레이트를 입력하세요:
enter-extra-params = FFmpeg 추가 인수를 입력하세요 (예: -crf 23):

rotation-analysis = 회전 분석

encoding = 인코딩 중

job-cancel = 취소
job-cancelling = 취소 중…
job-cancelled = 취소됨
job-elapsed = 경과 시간
job-eta = 현재 단계 남은 시간
job-frames = 프레임
job-reveal = 폴더에서 보기
job-details = 로그 펼치기
job-hide = 로그 접기
job-back = 편집 화면으로 돌아가기
job-speed = 처리 속도
job-waiting = 대기 중
job-finalizing = 출력 마무리 중…
job-copy = 로그 복사
job-save = 로그 저장
job-commands = FFmpeg 명령
job-average = 평균 속도
job-factor = 처리 배속
job-analysis = 회전 분석
job-encode = 영상 인코딩
