#!/usr/bin/env bash
# Regenerate the web/native thumbnail atlas from the original medallions.
# Requires ImageMagick 7. CharacterId 0 is faceless, then manifest order.
set -euo pipefail
cd "$(dirname "$0")"

frames=()
while read -r file; do
	frames+=( '(' "$file" -compose Over -background none -resize '160x160^' -gravity center -extent 160x160
		'(' -size 160x160 xc:none -fill white -draw 'circle 79.5,79.5 79.5,1.5' ')'
		-compose DstIn -composite ')' )
done < <(sed -n 's/^path = "\(.*\)"$/\1/p' characters/manifest.toml)
magick -limit thread 2 "${frames[@]}" -depth 8 -strip miff:- |
	magick montage miff:- -background none -tile 5x -geometry +0+0 \
		-define png:exclude-chunk=date,time PNG32:character-atlas.png
