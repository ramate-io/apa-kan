"""Pre-registered pairs. Generate from the root with Python 3.10 or later."""

import hashlib
import json


def seed(i, label):
    data = f"apa-kan/starter-225/v1/{i}/{label}".encode()
    return int.from_bytes(hashlib.sha256(data).digest()[:8], "little")


def manifest():
    rows = []
    used = set()
    for i in range(42):
        values = {key: seed(i, key) for key in ("a", "b", "a2", "b2", "play")}
        for v in values.values():
            assert v not in used
            used.add(v)
        rows.append(
            dict(
                pair=i,
                stage="pilot" if i < 2 else "score",
                changed="a" if i % 2 == 0 else "b",
                **values,
            )
        )
    return rows


if __name__ == "__main__":
    print(json.dumps(manifest(), indent=2))
