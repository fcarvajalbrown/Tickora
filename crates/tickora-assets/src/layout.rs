const ANCHOR: &str = "anchor_";
const NEEDED: [&str; 6] = ["piece", "x_cm", "y_cm", "z_cm", "yaw_deg", "scale"];

#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    pub piece: String,
    pub location: [f64; 3],
    pub yaw: f64,
    pub scale: f64,
    pub scale_x: f64,
    pub folder: String,
    pub instance: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub rows: Vec<Placement>,
    pub anchors: Vec<Placement>,
}

impl Layout {
    pub fn parse(csv: &str) -> Result<Layout, String> {
        let mut lines = csv.lines().zip(1..);
        let header: Vec<&str> = lines
            .next()
            .map(|(line, _)| line.split(',').collect())
            .unwrap_or_default();
        if let Some(missing) = NEEDED.iter().find(|name| !header.contains(*name)) {
            return Err(format!("has no {missing} column"));
        }
        let mut layout = Layout::default();
        for (line, number) in lines.filter(|(line, _)| !line.is_empty()) {
            let mut row = row(&header, line).map_err(|e| format!("line {number} {e}"))?;
            match row.piece.strip_prefix(ANCHOR) {
                Some(name) => {
                    row.piece = name.to_string();
                    layout.anchors.push(row);
                }
                None => layout.rows.push(row),
            }
        }
        Ok(layout)
    }
}

fn row(header: &[&str], line: &str) -> Result<Placement, String> {
    if line.contains('"') {
        return Err("has a quoted cell, which is not supported".to_string());
    }
    let cells: Vec<&str> = line.split(',').collect();
    if cells.len() != header.len() {
        return Err(format!(
            "has {} cells for {} columns",
            cells.len(),
            header.len()
        ));
    }
    let cell = |name: &str| {
        header
            .iter()
            .position(|column| *column == name)
            .map(|at| cells[at])
    };
    let number = |name: &str| {
        let text = cell(name).unwrap_or("1");
        text.parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
            .ok_or_else(|| format!("has {text:?} for {name}, which is not a number"))
    };
    let instance = match cell("instance") {
        None | Some("0") => false,
        Some("1") => true,
        Some(other) => return Err(format!("has {other:?} for instance, which is not 0 or 1")),
    };
    Ok(Placement {
        piece: cell("piece").unwrap_or_default().to_string(),
        location: [number("x_cm")?, number("y_cm")?, number("z_cm")?],
        yaw: number("yaw_deg")?,
        scale: number("scale")?,
        scale_x: number("scale_x")?,
        folder: cell("folder").unwrap_or_default().to_string(),
        instance,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchors_are_kept_apart_and_blank_lines_are_skipped() {
        let csv = "piece,x_cm,y_cm,z_cm,yaw_deg,scale\nanchor_cam,1,2,3,0,1\n\ncrate,4,5,6,90,2\n";
        let layout = Layout::parse(csv).unwrap();
        assert_eq!(layout.anchors[0].piece, "cam");
        assert_eq!(layout.anchors[0].location, [1.0, 2.0, 3.0]);
        assert_eq!(
            layout.rows,
            [Placement {
                piece: "crate".to_string(),
                location: [4.0, 5.0, 6.0],
                yaw: 90.0,
                scale: 2.0,
                scale_x: 1.0,
                folder: String::new(),
                instance: false,
            }]
        );
    }

    #[test]
    fn a_bad_cell_is_reported_with_its_line_and_column() {
        let header = "piece,x_cm,y_cm,z_cm,yaw_deg,scale,instance\n";
        for (row, line, column) in [
            ("a,1,2,3,0,1,0\nb,x,2,3,0,1,0", "line 3", "x_cm"),
            ("a,1,2,nan,0,1,0", "line 2", "z_cm"),
            ("a,1,2,3,0,inf,0", "line 2", "scale"),
            ("a,1,2,3,0,1,yes", "line 2", "instance"),
            ("a,1,2,3", "line 2", "4 cells for 7 columns"),
            ("\"a\",1,2,3,0,1,0", "line 2", "quoted"),
        ] {
            let error = Layout::parse(&format!("{header}{row}")).unwrap_err();
            assert!(error.contains(line) && error.contains(column), "{error}");
        }
        assert!(Layout::parse("").unwrap_err().contains("piece"));
        assert!(
            Layout::parse("piece,x_cm,y_cm,z_cm,scale\n")
                .unwrap_err()
                .contains("yaw_deg")
        );
    }
}
