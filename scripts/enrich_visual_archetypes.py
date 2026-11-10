import glob
import json
import os
import sys
from ultralytics import YOLO
from huggingface_hub import hf_hub_download

REPO_ID = "Anzhc/Race-Classification-FairFace-YOLOv8"
FILENAME = "Race-CLS-FairFace_yolov8m.pt"

RACE_MAP = {
    0: "Black",
    1: "East Asian",
    2: "Indian",
    3: "Latino_Hispanic",
    4: "Middle Eastern",
    5: "Southeast Asian",
    6: "White",
}

def derive_thai_archetype(race, gender_hint, vibes):
    gender_l = (gender_hint or "").lower()
    is_female = "female" in gender_l or "woman" in gender_l or "หญิง" in gender_l or "สาว" in gender_l

    if race == "East Asian":
        dom = "สาวหมวย" if is_female else "หนุ่มตี๋"
        archetypes = [dom, "โอปป้า" if not is_female else "สไตล์เกาหลี", "มินิมอล"]
        summary = f"สไตล์{dom} สะอาดตา {vibes[0]}"
    elif race == "Southeast Asian":
        dom = "สาวแซ่บ" if is_female else "หนุ่มคมเข้ม"
        archetypes = [dom, "สปอร์ต", "ลุยๆ"]
        summary = f"สไตล์{dom} สปอร์ต คมเข้ม"
    elif race == "White":
        dom = "สาวฝรั่ง" if is_female else "หนุ่มฝรั่ง"
        archetypes = [dom, "สายฝอ", "อินเตอร์"]
        summary = f"สไตล์{dom} สายฝอ สดใส"
    elif race in ["Latino_Hispanic", "Middle Eastern"]:
        dom = "สาวหน้าอินเตอร์" if is_female else "หนุ่มหน้าคมอินเตอร์"
        archetypes = [dom, "ลูกครึ่ง", "สายฝอ"]
        summary = f"สไตล์{dom} คมชัด น่าค้นหา"
    elif race == "Indian":
        dom = "สาวตาคม" if is_female else "หนุ่มตาคมเข้ม"
        archetypes = [dom, "สไตล์อินเตอร์"]
        summary = f"สไตล์{dom} คมเข้ม บุคลิกดี"
    else:
        dom = "สาวมั่น" if is_female else "หนุ่มเท่"
        archetypes = [dom, "เอกลักษณ์เฉพาะตัว", "สปอร์ต"]
        summary = f"สไตล์{dom} มั่นใจ คล่องแคล่ว"

    return dom, archetypes, summary

def main():
    print("=== Enriching 200 Mock Users with FairFace YOLOv8 Archetypes ===", flush=True)
    model_path = hf_hub_download(repo_id=REPO_ID, filename=FILENAME)
    model = YOLO(model_path)

    with open("data/mock_users_200.json", "r", encoding="utf-8") as f:
        mock_users = json.load(f)

    with open("backend/src/mock_users_catalog.json", "r", encoding="utf-8") as f:
        catalog = json.load(f)

    catalog_map = {item["id"]: item for item in catalog}

    print(f"Loaded {len(mock_users)} mock users.", flush=True)

    # Prepare photo list per user
    user_photos = []
    for u in mock_users:
        uid = u["user_id"]
        cards = sorted(glob.glob(f"data/media/public/profiles/{uid}/*/card.jpeg"))
        if not cards:
            # Fallback
            cards = [f"data/media/public/profiles/{uid}/card.jpeg"]
        user_photos.append((u, cards[0] if cards else None))

    # Batch infer
    batch_size = 50
    vibe_candidates = ["มินิมอล", "คาเฟ่", "สปอร์ต", "สายลุย", "สดใส", "คูลๆ", "อบอุ่น"]

    for i in range(0, len(user_photos), batch_size):
        chunk = user_photos[i:i + batch_size]
        valid_paths = [p for _, p in chunk if p and os.path.exists(p)]
        if valid_paths:
            res_list = model(valid_paths, device="cpu", verbose=False)
            res_idx = 0
            for u, p in chunk:
                if p and os.path.exists(p) and res_idx < len(res_list):
                    top1 = int(res_list[res_idx].probs.top1)
                    race = RACE_MAP.get(top1, "East Asian")
                    res_idx += 1
                else:
                    race = "East Asian"

                idx = u.get("index", 0)
                vibe = vibe_candidates[idx % len(vibe_candidates)]
                dom, archetypes, summary = derive_thai_archetype(race, u.get("gender"), [vibe])

                u["visual_archetypes"] = archetypes
                u["visual_summary"] = summary
                u["primary_race"] = race

                if u["user_id"] in catalog_map:
                    cat_item = catalog_map[u["user_id"]]
                    cat_item["visual_archetypes"] = archetypes
                    cat_item["visual_summary"] = summary
                    cat_item["primary_race"] = race

        print(f"Processed {min(i + batch_size, len(user_photos))}/{len(user_photos)} users...", flush=True)

    # Save data/mock_users_200.json
    with open("data/mock_users_200.json", "w", encoding="utf-8") as f:
        json.dump(mock_users, f, ensure_ascii=False, indent=2)

    # Save backend/src/mock_users_catalog.json
    with open("backend/src/mock_users_catalog.json", "w", encoding="utf-8") as f:
        json.dump(catalog, f, ensure_ascii=False, indent=2)

    print("✅ Successfully enriched data/mock_users_200.json and backend/src/mock_users_catalog.json!", flush=True)

if __name__ == "__main__":
    main()

