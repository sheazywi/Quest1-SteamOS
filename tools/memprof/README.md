# memprof

Per-process, per-group and kernel/GPU memory of the headset, a leak check over time, and the JS heap of Steam's UI pages, as a CSV and an HTML report. Read-only on the headset. `python -I memprof.py capture --label idle --seconds 60` (run from this folder; `-I` because tools/headset-dev/dis.py shadows the standard library when Python puts that folder on its path). See the header of memprof.py.
