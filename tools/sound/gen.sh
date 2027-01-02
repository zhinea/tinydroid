#!/bin/bash
# gen.sh: the small files with sound in tests/suite/res/raw, made with ffmpeg: half a second of 440 Hz on the left and 880 Hz on the right ("two"),
# or a second of 1000 Hz in one channel ("one"). What the tests expect of them is in Sound.java.
cd "$(dirname "$0")/../../tests/suite" && mkdir -p res/raw && cd res/raw
two() { ffmpeg -v error -y -f lavfi -i "sine=440:r=$1:d=0.5" -f lavfi -i "sine=880:r=$1:d=0.5" -filter_complex "[0]volume=4[a];[1]volume=4[b];[a][b]join=inputs=2:channel_layout=stereo" -map_metadata -1 "${@:2}"; }
one() { ffmpeg -v error -y -f lavfi -i "sine=1000:r=$1:d=1" -af volume=4 -ac 1 -map_metadata -1 "${@:2}"; }
two 44100 -c:a libmp3lame -b:a 64k -id3v2_version 0 mp3_stereo.mp3
one 22050 -c:a libmp3lame -q:a 9 -id3v2_version 0 mp3_mono.mp3
two 44100 -c:a libvorbis -q:a 0 -bitexact ogg_stereo.ogg
one 8000 -c:a adpcm_ima_wav -bitexact wav_mono.wav
two 11025 -c:a pcm_u8 -bitexact wav_stereo.wav
two 44100 -c:a flac -compression_level 12 -bitexact flac_stereo.flac
two 48000 -c:a libopus -b:a 48k -bitexact opus_stereo.opus
# the same two tones with ten pictures of 64 x 48, one second in all
ffmpeg -v error -y -f lavfi -i "testsrc=s=64x48:r=10:d=1" -f lavfi -i "sine=440:r=44100:d=1" -f lavfi -i "sine=880:r=44100:d=1" -filter_complex "[1]volume=4[a];[2]volume=4[b];[a][b]join=inputs=2:channel_layout=stereo[s]" -map 0:v -map "[s]" -c:v libx264 -pix_fmt yuv420p -g 5 -crf 30 -x264-params "threads=1" -c:a aac -b:a 48k -map_metadata -1 -bitexact mp4_stereo.mp4
# Matroska with nothing but sound; the packets of the second one are those of the Ogg file
two 44100 -c:a aac -b:a 48k -bitexact mkv_aac.mkv
ffmpeg -v error -y -i ogg_stereo.ogg -c copy -map_metadata -1 -bitexact mkv_vorbis.mkv
