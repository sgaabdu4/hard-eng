def warning(tide_cm, limit_cm):
    return "No cars: low tide" if tide_cm <= limit_cm else ""
