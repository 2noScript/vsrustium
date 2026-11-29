# Linux build and test image for VSRustium (port/tools/linux-build runs it on the Mac Studio, linux/arm64).
# Packages: GPUI's Linux platform (wu script/linux: xkbcommon, wayland, x11/xcb, fontconfig, freetype, vulkan, alsa),
# WebKitGTK 4.1 and libsecret for the webview and secrets, Xvfb and Mesa's Vulkan driver to run the app headless.
FROM node:24-trixie-slim AS node
FROM oven/bun:1.4.5-debian AS bun
FROM rust:1-trixie

RUN apt-get update && apt-get install -y --no-install-recommends \
      pkg-config clang \
      libasound2-dev libfontconfig-dev libfreetype-dev libwayland-dev libx11-xcb-dev libxcb1-dev libxkbcommon-x11-dev \
      libvulkan1 mesa-vulkan-drivers libssl-dev libzstd-dev libdbus-1-dev \
      libwebkit2gtk-4.1-dev libsecret-1-dev \
      xvfb xauth git file \
    && rm -rf /var/lib/apt/lists/*

COPY --from=node /usr/local/bin/node /usr/local/bin/node
# npm installs node-gyp for port/tools/package-linux's native module rebuilds.
COPY --from=node /usr/local/lib/node_modules/npm /usr/local/lib/node_modules/npm
RUN ln -s ../lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm
COPY --from=bun /usr/local/bin/bun /usr/local/bin/bun
