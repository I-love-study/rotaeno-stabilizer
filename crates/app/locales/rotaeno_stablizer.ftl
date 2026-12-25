app-title = Rotaeno Stabilizer
language = Language

# GPUI interface
about-project = About the Project
theme = Theme
encoding-mode = Encoding Mode
bitrate-mode = Bitrate
custom-mode = Extra Args
bitrate = Bitrate
extra-args = Extra Args
select = Select
pick-input = Choose input video
pick-cover = Choose cover image
picker-error = Could not open file picker
input-video = Input Video
cover-image = Cover Image
output-video = Output Video
mask-video = Mask Video
rotation-data = Rotation Data
force-overwrite = Force overwrite
start = Start
running = Running…
implementation = Processing backend
legacy = Legacy
pipeline = Pipeline
libplacebo = Libplacebo
auto-crop = Auto Crop (16:9)
circle-crop = Circle Crop
display-all = Display All
type = Type
codec = Codec
note = Note
frame-timing = Frame timing
cfr-only = CFR only
search-codecs = Search codecs…
fps = FPS
output-height = Output Height
rotation-version = Rotation
visual-rotation = Visual tracking (experimental)
test-hardware = Test
processing-finished = Processing finished
processing-failed = Processing failed
progress-frames = { $current } / { $total } frames
ok = OK
error-title = Error
theme-settings = Theme Settings
appearance = Appearance
system = System
light = Light
dark = Dark
system-accent = Use system accent color
close = Close
author = Author: ILStudy
project-homepage = Project homepage
accent-blue = Blue
accent-purple = Purple
accent-pink = Pink
accent-red = Red
accent-orange = Orange
accent-green = Green

# Codec
encoder = Encoder
decoder = Decoder
hw-test-empty = Please enter a codec name first.
hw-testing = 🔍 Testing { $codec }...
hw-none = No hardware acceleration found for { $codec }.
hw-error = ❌ { $error }

# HW table note column + codec availability status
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
format-other = other
kind-hw-encode = hardware encode
kind-hw-decode = hardware decode
kind-sw-encode = software encode
kind-sw-decode = software decode
codec-ok = ✓ { $codec } works on this machine
codec-fail = ✗ { $codec } is not available on this machine

# Processing
preprocessing = Preprocessing...
computing-rotation = Computing Rotation...
generating-video = Generating Video...
generating-mask = Generating Mask...
task-finished = Task Finished!
processing = Processing...

# Status
ready = Ready
running = Running...
completed = Completed
error = Error

# Errors
ffmpeg-not-found = ffmpeg not found. Please install ffmpeg first.
ffprobe-not-found = ffprobe not found. Please install ffmpeg first.
video-not-found = Input video not found.
file-exists = Output file already exists: { $path }
unknown-error = An error occurred: { $error }

# Warning
warning-title = Warning
warning-not-official = This is not an official video stabilizer.
warning-understand = Understood
warning-leave = I'll not use it!
warning-file-exists = The following file(s) already exist. Overwrite?
warning-yes = Yes
warning-no = No
force-rewrite = Enable "Force overwrite" to replace them.

# CLI
enter-input-video = Please enter the input video path:
enter-output-video = Please enter the output video path (leave blank to skip):
enter-mask-path = Please enter the mask output path (leave blank to skip):
enter-cmd-path = Please enter the rotation data path (leave blank to skip):
enter-rotation-version = Rotation (1, 2, visual)：
enable-auto-crop = Enable auto 16:9 cropping?
enable-circle-crop = Enable circular cropping?
enable-display-all = Output square version?
enter-height = Enter output height (0 for auto):
enter-encoder = Enter encoder (leave blank for auto):
enter-bitrate = Enter bitrate:
enter-extra-params = Enter extra ffmpeg args (e.g. -crf 23):

rotation-analysis = Rotation analysis

encoding = Encoding

job-cancel = Cancel
job-cancelling = Cancelling…
job-cancelled = Cancelled
job-elapsed = Elapsed
job-eta = Stage remaining
job-frames = Frames
job-reveal = Show in folder
job-details = Show log
job-hide = Hide log
job-back = Back to editor
job-speed = Speed
job-waiting = Waiting
job-finalizing = Finalizing output…
job-copy = Copy log
job-save = Save log
job-commands = FFmpeg commands
job-average = Average speed
job-factor = Speed factor
job-analysis = Rotation analysis
job-encode = Video encoding
