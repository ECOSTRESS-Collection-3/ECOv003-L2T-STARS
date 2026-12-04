#!/bin/bash

# Script to render ECOSTRESS STARS Data Products User Guide to PDF
# Requires pandoc and XeLaTeX

cd "$(dirname "$0")" || exit 1

echo "Rendering ECOv003 L2T STARS User Guide to PDF..."

pandoc "ECOv003_L2_STARS_User_Guide.md" \
    -f markdown+tex_math_dollars+pipe_tables \
    --pdf-engine=xelatex \
    --columns=120 \
    --variable mainfont="Arial Unicode MS" \
    --variable geometry="margin=1in" \
    --variable fontsize="11pt" \
    --variable linestretch="1.2" \
    --table-of-contents \
    --toc-depth=2 \
    --number-sections \
    --metadata title="ECOSTRESS STARS NDVI & Albedo User Guide" \
    -o "ECOv003_L2_STARS_User_Guide.pdf"

if [ $? -eq 0 ]; then
    echo "✅ PDF successfully generated: ECOv003_L2_STARS_User_Guide.pdf"
else
    echo "❌ Error generating PDF"
    exit 1
fi