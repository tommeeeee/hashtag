# worker/visual_profiler.py
"""
Visual Profiler Service (Tier 1 & Tier 2 Pipeline)
1. Fast Vision Feature Extraction: YOLOv8 FairFace Classification (Race / Phenotype)
   Model: Anzhc/Race-Classification-FairFace-YOLOv8 (Race-CLS-FairFace_yolov8m.pt)
2. Multimodal LLM Translation: Gemini 1.5 Flash Vibe & Archetype Tagging ("หนุ่มตี๋", "สาวหมวย", "สาวแซ่บ", etc.)
3. Multi-Photo Averaging: Aggregates across up to 5 user photos (like Tinder)
"""

import json
import os
import sys
from typing import Any, Dict, List, Optional
from PIL import Image

try:
    from huggingface_hub import hf_hub_download
    from ultralytics import YOLO
    import google.generativeai as genai
except ImportError:
    pass

# Actual class names from Anzhc/Race-Classification-FairFace-YOLOv8
FAIRFACE_LABELS = {
    0: "Black",
    1: "East Asian",
    2: "Indian",
    3: "Latino_Hispanic",
    4: "Middle Eastern",
    5: "Southeast Asian",
    6: "White",
}

class VisualProfiler:
    def __init__(
        self,
        model_repo: str = "Anzhc/Race-Classification-FairFace-YOLOv8",
        model_filename: str = "Race-CLS-FairFace_yolov8m.pt",
    ):
        self.yolo_model = None
        self.vlm_model = None
        self._init_models(model_repo, model_filename)

    def _init_models(self, model_repo: str, model_filename: str):
        try:
            weights_path = hf_hub_download(repo_id=model_repo, filename=model_filename)
            self.yolo_model = YOLO(weights_path)
            print(f"[VisualProfiler] Loaded YOLOv8 FairFace model from {weights_path}", file=sys.stderr)
        except Exception as e:
            print(f"[VisualProfiler] Warning: FairFace weights load notice ({e}). Fallback active.", file=sys.stderr)

        api_key = os.environ.get("GEMINI_API_KEY")
        if api_key:
            try:
                genai.configure(api_key=api_key)
                self.vlm_model = genai.GenerativeModel("gemini-1.5-flash")
            except Exception as e:
                print(f"[VisualProfiler] Gemini VLM notice: {e}", file=sys.stderr)

    def analyze_profile_photo(self, image_path: str, gender_hint: Optional[str] = None) -> Dict[str, Any]:
        """
        Step 1: FairFace Classification (Tier 1)
        Step 2: Multimodal VLM Archetype & Vibe Enrichment (Tier 2)
        """
        classification_summary = {
            "primary_race": "Southeast Asian",
            "confidence": 0.80,
            "scores": {k: 0.14 for k in FAIRFACE_LABELS.values()},
        }
        if self.yolo_model and os.path.exists(image_path):
            try:
                results = self.yolo_model.predict(source=image_path, verbose=False)
                probs = results[0].probs
                top1_index = int(probs.top1)
                top1_conf = float(probs.top1conf)
                primary_race = FAIRFACE_LABELS.get(top1_index, "Southeast Asian")
                classification_summary = {
                    "primary_race": primary_race,
                    "confidence": round(top1_conf, 3),
                    "scores": {FAIRFACE_LABELS[i]: round(float(p), 3) for i, p in enumerate(probs.data)},
                }
            except Exception as e:
                print(f"[VisualProfiler] FairFace inference fallback: {e}", file=sys.stderr)

        primary_race = classification_summary["primary_race"]
        top1_conf = classification_summary["confidence"]
        is_female = bool(gender_hint and any(w in gender_hint.lower() for w in ["female", "woman", "หญิง", "สาว"]))

        # Step 2: Multimodal LLM Translation (if VLM available)
        if self.vlm_model and os.path.exists(image_path):
            try:
                img = Image.open(image_path)
                prompt = f"""
                วิเคราะห์รูปโปรไฟล์ของผู้ใช้นี้สำหรับระบบหาคู่ โดยมีข้อมูลผลลัพธ์จาก Classification Model ดังนี้:
                - Primary Phenotype: {primary_race} (Confidence: {top1_conf:.2f})
                - All Probabilities: {classification_summary['scores']}
                - Stated Gender: {gender_hint or 'Not specified'}

                งานของคุณ:
                1. ประเมินว่ารูปนี้เข้าข่าย Look & Vibe ยอดนิยมแบบใดในไทย (เช่น หนุ่มตี๋, สาวหมวย, สาวแซ่บ, สาวหน้าอินเตอร์, หนุ่มคมเข้ม, สายฝรั่ง, สไตล์มินิมอล/เกาหลี)
                2. ให้คำจำกัดความ "Vibe & Style": (เช่น 'แซ่บ/มั่นใจ', 'น่ารัก/สดใส', 'สปอร์ต', 'เรียบร้อย/ภูมิฐาน')

                ตอบกลับเป็น JSON format เท่านั้น:
                {{
                  "visual_archetypes": ["หนุ่มตี๋" หรือ "สาวแซ่บ" ...],
                  "vibes": ["มั่นใจ", "สายปาร์ตี้", ...],
                  "aesthetic_style": "korean_clean | bold_sexy | sporty | minimal_cafe | casual",
                  "skin_tone_desc": "fair | warm_tan | golden",
                  "summary_phrase": "หนุ่มตี๋ลุคสะอาด สไตล์มินิมอล"
                }}
                """
                response = self.vlm_model.generate_content([prompt, img])
                cleaned_text = response.text.strip().removeprefix("```json").removesuffix("```").strip()
                enriched = json.loads(cleaned_text)
                return {
                    "classifier_raw": classification_summary,
                    "enriched_tags": enriched,
                }
            except Exception as e:
                print(f"[VisualProfiler] VLM Enrichment fallback: {e}", file=sys.stderr)

        # Deterministic Archetype mapping fallback based on FairFace & gender
        archetypes = []
        vibes = ["มีเสน่ห์", "สไตล์ธรรมชาติ"]
        if primary_race == "East Asian":
            archetypes.append("สาวหมวย" if is_female else "หนุ่มตี๋")
            vibes = ["สะอาดตา", "มินิมอล"]
        elif primary_race == "White":
            archetypes.append("สาวฝรั่ง" if is_female else "หนุ่มฝรั่ง")
            vibes = ["อินเตอร์", "คลาสสิก"]
        else:
            archetypes.append("สาวหน้าอินเตอร์" if is_female else "หนุ่มคมเข้ม")
            vibes = ["คมเข้ม", "มีเสน่ห์"]

        return {
            "classifier_raw": classification_summary,
            "enriched_tags": {
                "visual_archetypes": archetypes,
                "vibes": vibes,
                "aesthetic_style": "korean_clean" if primary_race == "East Asian" else "casual",
                "skin_tone_desc": "fair" if primary_race in ("East Asian", "White") else "warm_tan",
                "summary_phrase": archetypes[0] if archetypes else "สไตล์ธรรมชาติ",
            },
        }

    def analyze_multiple_photos(self, image_paths: List[str], gender_hint: Optional[str] = None) -> Dict[str, Any]:
        """
        Processes up to 5 photos (like Tinder) and calculates a balanced, averaged
        visual archetype and vibe representation across all photos.
        """
        valid_paths = [p for p in image_paths if os.path.exists(p)][:5]
        if not valid_paths:
            return {
                "photo_count": 0,
                "dominant_archetype": "สไตล์ธรรมชาติ เข้าถึงง่าย",
                "archetypes": [],
                "vibes": ["friendly"],
                "summary_phrase": "สไตล์ธรรมชาติ เข้าถึงง่าย",
            }

        photo_results = [self.analyze_profile_photo(p, gender_hint) for p in valid_paths]

        # 1. Average race probabilities across all photos
        avg_scores = {race: 0.0 for race in FAIRFACE_LABELS.values()}
        for r in photo_results:
            scores = r.get("classifier_raw", {}).get("scores", {})
            for k, v in scores.items():
                avg_scores[k] = avg_scores.get(k, 0.0) + v

        count = len(photo_results)
        for k in avg_scores:
            avg_scores[k] = round(avg_scores[k] / count, 3)

        primary_race = max(avg_scores.items(), key=lambda x: x[1])[0]
        confidence = avg_scores[primary_race]

        # 2. Archetype frequency & weight aggregation
        archetype_freq: Dict[str, int] = {}
        vibe_freq: Dict[str, int] = {}
        for r in photo_results:
            enriched = r.get("enriched_tags", {})
            for a in enriched.get("visual_archetypes", []):
                archetype_freq[a] = archetype_freq.get(a, 0) + 1
            for v in enriched.get("vibes", []):
                vibe_freq[v] = vibe_freq.get(v, 0) + 1

        sorted_archetypes = sorted(archetype_freq.items(), key=lambda x: x[1], reverse=True)
        top_archetypes = [a for a, _ in sorted_archetypes]
        sorted_vibes = sorted(vibe_freq.items(), key=lambda x: x[1], reverse=True)
        top_vibes = [v for v, _ in sorted_vibes[:4]]

        is_female = bool(gender_hint and any(w in gender_hint.lower() for w in ["female", "woman", "หญิง", "สาว"]))
        if top_archetypes:
            dominant_archetype = top_archetypes[0]
        elif primary_race == "East Asian":
            dominant_archetype = "สาวหมวย" if is_female else "หนุ่มตี๋"
        elif primary_race == "White":
            dominant_archetype = "สาวฝรั่ง" if is_female else "หนุ่มฝรั่ง"
        else:
            dominant_archetype = "สาวหน้าอินเตอร์" if is_female else "หนุ่มคมเข้ม"

        summary = f"{dominant_archetype} (วิเคราะห์เฉลี่ยจาก {count} รูป)"
        if top_vibes:
            summary = f"{dominant_archetype} สไตล์{top_vibes[0]} (วิเคราะห์เฉลี่ยจาก {count} รูป)"

        return {
            "photo_count": count,
            "primary_race": primary_race,
            "average_confidence": confidence,
            "dominant_archetype": dominant_archetype,
            "archetypes": top_archetypes or [dominant_archetype],
            "vibes": top_vibes,
            "summary_phrase": summary,
            "averaged_scores": avg_scores,
            "individual_photos": photo_results,
        }

if __name__ == "__main__":
    args = sys.argv[1:]
    gender = None
    files = []
    for arg in args:
        if arg.startswith("--gender="):
            gender = arg.split("=", 1)[1]
        elif os.path.exists(arg):
            files.append(arg)

    profiler = VisualProfiler()
    if files:
        result = profiler.analyze_multiple_photos(files, gender_hint=gender)
        print(json.dumps(result, ensure_ascii=False, indent=2))
    else:
        print(json.dumps({"status": "ready", "model": "Anzhc/Race-Classification-FairFace-YOLOv8"}))
