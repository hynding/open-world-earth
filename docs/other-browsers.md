# Other browsers than Chromium

The page needs WebGPU. The gate plays it in Chromium only. This says what is known of the others,
and how to look again.

| Browser | WebGPU by itself | Tried |
| --- | --- | --- |
| Chrome, Edge | 113 and newer | every gate |
| Firefox on Windows | 141 and newer | the Linux build of 162, with WebGPU switched on |
| Firefox on macOS | 145 (Apple silicon), 147 (Intel) | as above |
| Firefox on Linux, Android | behind a switch in `about:config` | as above |
| Safari on macOS, iOS, iPadOS, visionOS | 26 and newer | not Safari itself; WebKit on Linux without drawing |

Versions are from the [status page of the WebGPU group](https://github.com/gpuweb/gpuweb/wiki/Implementation-Status),
copy of 2026-11-13. `whyNoGraphics` in `apps/client-web/index.html` tells players the same.

## What WebKit on Linux shows, and what it does not

WebKitGTK has no WebGPU. The game was played in it with a graphics card that draws nothing, so
what was tried is all but the picture: loading, the world, walking, touch, sound, saves. The
shaders were tried by themselves in WebKit's own shader compiler, `wgslc`, which is part of its
source:

1. Get WebKit's source, such as Ubuntu's `apt-get source webkit2gtk`.
2. Configure it with `-DPORT=JSCOnly -DENABLE_WEBGPU=ON -DENABLE_API_TESTS=OFF` and Clang, and
   build the target `wgslc`. On 4 cores it takes 6 minutes.
3. Play the page with `GPUDevice.prototype.createShaderModule` wrapped so that it keeps each text.
4. `wgslc --apple-gpu-family=7 shader.wgsl` for each; families 4, 7 and 9 are an older phone,
   an M1 and a newer phone.

Do this after a new version of Bevy (decision record 0800).

## Rules for new code

- No second name for a picture or sampler in a shader (`let t = some_texture;`).
- Sound that is opened before a press has to ask again at every press until it runs.
- Ask a microphone or a camera for what it may lack with a second try without it.
- Storage may be full or emptied: go on without it, and say so.
