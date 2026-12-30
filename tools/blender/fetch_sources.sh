#!/bin/sh
# What men.py and motion.py build the infantry from, into tools/blender/sources.
# The body and its weights are MakeHuman's (CC0); the motion capture is Carnegie
# Mellon's (mocap.cs.cmu.edu, free for any use), converted to BVH by Bruce Hahne.
set -e
cd "$(dirname "$0")" && mkdir -p sources && cd sources
get() { [ -s "$(basename "$1")" ] || curl -sfLO "$1"; }
mh=https://raw.githubusercontent.com/makehumancommunity/mpfb2/master/src/mpfb/data
get $mh/3dobjs/base.obj
get $mh/rigs/standard/rig.cmu_mb.json
get $mh/rigs/standard/weights.cmu_mb.json
get $mh/mesh_metadata/basemesh_vertex_groups.json
for t in caucasian-male-young universal-male-young-averagemuscle-averageweight universal-male-young-maxmuscle-averageweight; do
    get $mh/targets/macrodetails/$t.target.gz
done
cmu=https://raw.githubusercontent.com/una-dinosauria/cmu-mocap/master/data
for t in 124/124_01 077/77_02 077/77_03 077/77_04 127/127_06 140/140_02 007/07_01; do get $cmu/$t.bvh; done
