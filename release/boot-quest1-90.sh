#!/bin/sh
# Experimental: the same RAM boot with the 90 Hz panel image (Samsung panels only, docs/direct-scanout.md).
# Rebooting the headset brings back its normal system.
Q1_IMAGE=boot-native-holo-90.img exec "$(dirname "$0")/boot-quest1.sh"
