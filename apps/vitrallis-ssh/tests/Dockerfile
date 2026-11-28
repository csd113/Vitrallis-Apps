FROM rust:bookworm@sha256:75d26c23c24cc6ea1cdabf0714a6bff8fd7bf3248716043fd7ae86dac7f41b94
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends libsdl2-dev openssh-server xvfb xauth xdotool x11-apps python3 python3-pil fonts-dejavu-core librsvg2-bin dbus-x11 gnome-keyring libsecret-tools procps && rm -rf /var/lib/apt/lists/*
WORKDIR /work
