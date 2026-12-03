//! Grand dossier illustré par des images : dos (SVG) derrière, feuille portant
//! les images au milieu, rabat (SVG) devant.

use eframe::egui::{
    Color32, CornerRadius, Painter, Pos2, Rect, Stroke, StrokeKind, TextureHandle, pos2, vec2,
};

use super::icons::{Icon, Icons};

const SHEET_OUTLINE: Color32 = Color32::from_rgb(143, 106, 16);

/// Dessine le dossier dans le carré `rect`. `tint` sert à la sélection et aux
/// fichiers cachés.
pub fn paint(
    painter: &Painter,
    icons: &Icons,
    rect: Rect,
    images: &[TextureHandle],
    tint: Color32,
) {
    if images.is_empty() {
        icons.paint(painter, rect, Icon::Folder, tint);
        return;
    }
    // Coordonnées relatives au carré (0 à 1), comme dans les SVG (sur 96).
    let at = |x: f32, y: f32| rect.min + vec2(x * rect.width(), y * rect.height());
    let line = Stroke::new((rect.width() / 96.0).max(1.0), SHEET_OUTLINE * tint);

    icons.paint(painter, rect, Icon::FolderBack, tint);

    // Avec plusieurs images, le rabat descend pour que la rangée du bas reste
    // visible.
    let (bottom, front) = match images.len() {
        1 => (0.84, Icon::FolderFrontOne),
        _ => (0.74, Icon::FolderFrontMany),
    };
    let sheet = Rect::from_min_max(at(0.13, 0.19), at(0.87, bottom));
    let corner = CornerRadius::same((rect.width() / 40.0).round().clamp(1.0, 6.0) as u8);
    painter.rect_filled(sheet, corner, Color32::WHITE * tint);
    let border = (rect.width() / 64.0).max(1.0);
    let cells = layout(sheet.shrink(border), images.len(), border);
    for (texture, cell) in images.iter().zip(cells) {
        let uv = crop_to_fill(texture.size_vec2().to_pos2(), cell);
        painter.image(texture.id(), cell, uv, tint);
    }
    painter.rect_stroke(sheet, corner, line, StrokeKind::Outside);

    icons.paint(painter, rect, front, tint);
}

/// Emplacements des images : pleine feuille, deux colonnes, une grande et
/// deux petites, ou grille de quatre.
fn layout(area: Rect, count: usize, gap: f32) -> Vec<Rect> {
    let half = vec2((area.width() - gap) / 2.0, (area.height() - gap) / 2.0);
    let left = area.min.x;
    let right = area.max.x - half.x;
    let upper = area.min.y;
    let lower = area.max.y - half.y;
    let small = |x, y| Rect::from_min_size(pos2(x, y), half);
    let column = |x| Rect::from_min_size(pos2(x, upper), vec2(half.x, area.height()));

    match count {
        0 => Vec::new(),
        1 => vec![area],
        2 => vec![column(left), column(right)],
        3 => vec![column(left), small(right, upper), small(right, lower)],
        _ => vec![
            small(left, upper),
            small(right, upper),
            small(left, lower),
            small(right, lower),
        ],
    }
}

/// Zone de texture (UV) à afficher pour couvrir `target` sans déformation.
fn crop_to_fill(texture_size: Pos2, target: Rect) -> Rect {
    let source = texture_size.x / texture_size.y;
    let wanted = target.width() / target.height();
    let visible = if source > wanted {
        vec2(wanted / source, 1.0)
    } else {
        vec2(1.0, source / wanted)
    };
    Rect::from_center_size(pos2(0.5, 0.5), visible)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lays_out_cells_inside_without_overlap() {
        let area = Rect::from_min_size(Pos2::ZERO, vec2(41.0, 31.0));
        for count in 1..=4 {
            let cells = layout(area, count, 1.0);
            assert_eq!(cells.len(), count);
            for (i, a) in cells.iter().enumerate() {
                assert!(area.contains_rect(*a));
                assert!(cells[i + 1..].iter().all(|b| !a.intersects(*b)));
            }
        }
    }

    #[test]
    fn crops_the_longest_side() {
        let square = Rect::from_min_size(Pos2::ZERO, vec2(10.0, 10.0));
        assert_eq!(
            crop_to_fill(pos2(200.0, 100.0), square).size(),
            vec2(0.5, 1.0)
        );
        assert_eq!(
            crop_to_fill(pos2(100.0, 200.0), square).size(),
            vec2(1.0, 0.5)
        );
    }
}
