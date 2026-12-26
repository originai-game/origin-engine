#!/bin/bash
cat /tmp/hbparts/part.* | tar xz -C labs/world
exec ./job.sh
