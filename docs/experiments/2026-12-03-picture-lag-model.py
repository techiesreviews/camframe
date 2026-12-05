"""Queue model for docs/experiments/2026-12-03-picture-lags-behind-the-sound.md.

Simulates 20 s of camera frames for each case, skips the first quarter, and
prints how old the shown frame is when CamFrame shows it (median, maximum in
brackets) for the Windows baseline, the Mac baseline and variant A.

Run: python3 docs/experiments/2026-12-03-picture-lag-model.py
"""

import statistics


def sim(interval, t_proc, mode, n_buf=4, seconds=20):
    caps = [i * interval for i in range(int(seconds * 1000 / interval))]
    queue, ages, t, ci = [], [], 0.0, 0
    while ci < len(caps) or queue:
        while ci < len(caps) and caps[ci] <= t:
            if not (mode == "fifo" and len(queue) >= n_buf):  # full driver drops the new frame
                queue.append(caps[ci])
            ci += 1
        if not queue:
            if ci >= len(caps):
                break
            t = caps[ci]
            continue
        if mode == "fifo":  # Windows
            frame = queue.pop(0)
        elif mode == "oldest_drain":  # macOS
            frame = queue[0]
            queue.clear()
        else:  # variant A
            frame = queue[-1]
            queue.clear()
        t += t_proc
        ages.append(t - frame)
    ages = ages[len(ages) // 4:]
    return statistics.median(ages), max(ages)


cases = [  # camera frame time in ms, work per frame in ms
    ("720p MJPEG, bubble", 1000 / 60, 5.0),
    ("1080p MJPEG, bubble with glow", 1000 / 60, 12.4),
    ("1080p NV12/YUYV, full screen with glow", 1000 / 60, 15.3),
    ("the same, CPU 1.5x slower", 1000 / 60, 23.0),
    ("2160p MJPEG, bubble", 1000 / 30, 40.6),
    ("2160p NV12, full screen", 1000 / 30, 80.0),
]

if __name__ == "__main__":
    for name, interval, work in cases:
        print(name, *("%.0f (%.0f)" % sim(interval, work, mode)
                      for mode in ("fifo", "oldest_drain", "newest")), sep=" | ")
