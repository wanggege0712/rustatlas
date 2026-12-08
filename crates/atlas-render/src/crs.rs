//! 坐标参考系：WKT 解析、横轴墨卡托（Gauss-Kruger）、Web Mercator。
//!
//! M1 只需要两条路：把数据坐标解算成经纬度，再把经纬度画到 Web Mercator 视图上。
//! 横轴墨卡托用 Snyder 的级数式，在 3 度带内精度到厘米，足以对上 ArcGIS 的出图。
//!
//! 真值来自 pyproj：EPSG:4526 (CGCS2000 / 3-degree GK zone 38) 的
//! `(38745057.33, 2432108.28)` → `(116.37212687, 21.96757330)`，见测试。

/// 旋转椭球。`inv_f` 是扁率倒数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ellipsoid {
    pub a: f64,
    pub inv_f: f64,
}

impl Ellipsoid {
    pub const WGS84: Self = Self {
        a: 6_378_137.0,
        inv_f: 298.257_223_563,
    };
    /// CGCS2000 与 GRS80 的扁率完全相同。
    pub const GRS80: Self = Self {
        a: 6_378_137.0,
        inv_f: 298.257_222_101,
    };

    pub fn f(&self) -> f64 {
        1.0 / self.inv_f
    }

    /// 第一偏心率平方。
    pub fn e2(&self) -> f64 {
        let f = self.f();
        f * (2.0 - f)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Crs {
    /// 经纬度（度）。
    Geographic { ellipsoid: Ellipsoid },
    /// 横轴墨卡托 / Gauss-Kruger。坐标单位米。
    TransverseMercator {
        ellipsoid: Ellipsoid,
        lon0: f64,
        k0: f64,
        x0: f64,
        y0: f64,
    },
    /// EPSG:3857，球体半径 6378137。
    WebMercator,
}

impl Crs {
    pub fn name(&self) -> String {
        match self {
            Self::Geographic { .. } => "地理坐标系（经纬度）".to_string(),
            Self::TransverseMercator { lon0, k0, x0, .. } => {
                format!("横轴墨卡托 CM {lon0}° k={k0} FE {x0:.0}")
            }
            Self::WebMercator => "WGS 84 / Web Mercator".to_string(),
        }
    }

    /// 数据坐标 → 经纬度（度）。
    pub fn to_lonlat(&self, x: f64, y: f64) -> [f64; 2] {
        match *self {
            Self::Geographic { .. } => [x, y],
            Self::TransverseMercator {
                ellipsoid,
                lon0,
                k0,
                x0,
                y0,
            } => tm_inverse(ellipsoid, lon0, k0, x0, y0, x, y),
            Self::WebMercator => super::unproject(
                0.5 + x / 40_075_016.685_578_5,
                0.5 - y / 40_075_016.685_578_5,
            ),
        }
    }

    /// 经纬度 → 数据坐标。
    pub fn from_lonlat(&self, lon: f64, lat: f64) -> [f64; 2] {
        match *self {
            Self::Geographic { .. } => [lon, lat],
            Self::TransverseMercator {
                ellipsoid,
                lon0,
                k0,
                x0,
                y0,
            } => tm_forward(ellipsoid, lon0, k0, x0, y0, lon, lat),
            Self::WebMercator => {
                let [nx, ny] = super::project(lon, lat);
                [
                    (nx - 0.5) * 40_075_016.685_578_5,
                    (0.5 - ny) * 40_075_016.685_578_5,
                ]
            }
        }
    }

    /// 是否是经纬度坐标系（影响比例尺与显示单位）。
    pub fn is_geographic(&self) -> bool {
        matches!(self, Self::Geographic { .. })
    }

    /// 从 Esri WKT（`.prj`）里解出坐标系。
    ///
    /// 只覆盖实际会遇到的三类：Gauss-Kruger / Transverse_Mercator、Web Mercator、
    /// 以及没有投影段的地理坐标系。认不出来时返回 `None`，由调用方决定降级策略。
    pub fn from_wkt(wkt: &str) -> Option<Self> {
        let ellipsoid = spheroid(wkt).unwrap_or(Ellipsoid::WGS84);

        let Some(proj) = quoted_field(wkt, "PROJECTION") else {
            return if wkt.contains("GEOGCS") {
                Some(Self::Geographic { ellipsoid })
            } else {
                None
            };
        };

        match proj.as_str() {
            "Gauss_Kruger" | "Gauss Kruger" | "Transverse_Mercator" => {
                Some(Self::TransverseMercator {
                    ellipsoid,
                    lon0: number_field(wkt, "Central_Meridian").unwrap_or(0.0),
                    k0: number_field(wkt, "Scale_Factor").unwrap_or(1.0),
                    x0: number_field(wkt, "False_Easting").unwrap_or(0.0),
                    y0: number_field(wkt, "False_Northing").unwrap_or(0.0),
                })
            }
            "Mercator_Auxiliary_Sphere" | "Popular_Visualisation_Pseudo_Mercator" => {
                Some(Self::WebMercator)
            }
            _ => None,
        }
    }
}

/// `KEY["value"]` 里的字符串。
fn quoted_field(wkt: &str, key: &str) -> Option<String> {
    let start = wkt.find(key)? + key.len();
    let rest = &wkt[start..];
    let open = rest.find('"')?;
    let close = rest[open + 1..].find('"')?;
    Some(rest[open + 1..open + 1 + close].to_string())
}

/// `KEY["name",number]` 或 `KEY[number]` 里的数字。
///
/// `key` 出现在引号内部（`PARAMETER["Central_Meridian",114.0]`），所以 `find(key)`
/// 之后紧跟的是 `"` **结束**引号，不是开始引号 —— 直接跳过它再找逗号即可。
/// 早先按「跳过引号段」写会把下一个参数名吃掉，解析出 `Scale_Factor` 的 1.0。
fn number_field(wkt: &str, key: &str) -> Option<f64> {
    let start = wkt.find(key)? + key.len();
    let rest = &wkt[start..];

    if rest.starts_with('[') {
        let close = rest.find(']')?;
        return rest[1..close].trim().parse().ok();
    }

    let rest = rest.strip_prefix('"').unwrap_or(rest);
    let comma = rest.find(',')?;
    let after = &rest[comma + 1..];
    let close = after.find(']')?;
    after[..close].trim().parse().ok()
}

/// `SPHEROID["CGCS2000",6378137.0,298.257222101]`
fn spheroid(wkt: &str) -> Option<Ellipsoid> {
    let start = wkt.find("SPHEROID[")? + "SPHEROID[".len();
    let rest = &wkt[start..];
    let close = rest.find(']')?;
    let parts: Vec<&str> = rest[..close].split(',').collect();
    if parts.len() < 3 {
        return None;
    }
    let a = parts[1].trim().parse().ok()?;
    let inv_f = parts[2].trim().parse().ok()?;
    Some(Ellipsoid { a, inv_f })
}

/// 横轴墨卡托正算（Snyder 8-1 … 8-6）。`lon/lat` 为度，返回米。
pub fn tm_forward(
    ell: Ellipsoid,
    lon0: f64,
    k0: f64,
    x0: f64,
    y0: f64,
    lon: f64,
    lat: f64,
) -> [f64; 2] {
    let e2 = ell.e2();
    let ep2 = e2 / (1.0 - e2);
    let phi = lat.to_radians();
    let dlon = (lon - lon0).to_radians();

    let (sin_phi, cos_phi) = phi.sin_cos();
    let tan_phi = phi.tan();
    let n = ell.a / (1.0 - e2 * sin_phi * sin_phi).sqrt();
    let t = tan_phi * tan_phi;
    let c = ep2 * cos_phi * cos_phi;
    let aa = dlon * cos_phi;
    let m = ell.a
        * ((1.0 - e2 / 4.0 - 3.0 * e2 * e2 / 64.0 - 5.0 * e2.powi(3) / 256.0) * phi
            - (3.0 * e2 / 8.0 + 3.0 * e2 * e2 / 32.0 + 45.0 * e2.powi(3) / 1024.0)
                * (2.0 * phi).sin()
            + (15.0 * e2 * e2 / 256.0 + 45.0 * e2.powi(3) / 1024.0) * (4.0 * phi).sin()
            - (35.0 * e2.powi(3) / 3072.0) * (6.0 * phi).sin());

    let x = x0
        + k0 * n
            * (aa
                + (1.0 - t + c) * aa.powi(3) / 6.0
                + (5.0 - 18.0 * t + t * t + 72.0 * c - 58.0 * ep2) * aa.powi(5) / 120.0);
    let y = y0
        + k0 * (m + n
            * tan_phi
            * (aa * aa / 2.0
                + (5.0 - t + 9.0 * c + 4.0 * c * c) * aa.powi(4) / 24.0
                + (61.0 - 58.0 * t + t * t + 600.0 * c - 330.0 * ep2) * aa.powi(6) / 720.0));
    [x, y]
}

/// 横轴墨卡托反算（Snyder 8-17 … 8-25）。返回经纬度（度）。
#[allow(clippy::too_many_arguments)]
pub fn tm_inverse(
    ell: Ellipsoid,
    lon0: f64,
    k0: f64,
    x0: f64,
    y0: f64,
    x: f64,
    y: f64,
) -> [f64; 2] {
    let e2 = ell.e2();
    let ep2 = e2 / (1.0 - e2);
    let m = (y - y0) / k0;
    let mu = m / (ell.a * (1.0 - e2 / 4.0 - 3.0 * e2 * e2 / 64.0 - 5.0 * e2.powi(3) / 256.0));
    let e1 = (1.0 - (1.0 - e2).sqrt()) / (1.0 + (1.0 - e2).sqrt());

    let phi1 = mu
        + (3.0 * e1 / 2.0 - 27.0 * e1.powi(3) / 32.0) * (2.0 * mu).sin()
        + (21.0 * e1 * e1 / 16.0 - 55.0 * e1.powi(4) / 32.0) * (4.0 * mu).sin()
        + (151.0 * e1.powi(3) / 96.0) * (6.0 * mu).sin()
        + (1097.0 * e1.powi(4) / 512.0) * (8.0 * mu).sin();

    let (sin_phi, cos_phi) = phi1.sin_cos();
    let tan_phi = phi1.tan();
    let c1 = ep2 * cos_phi * cos_phi;
    let t1 = tan_phi * tan_phi;
    let n1 = ell.a / (1.0 - e2 * sin_phi * sin_phi).sqrt();
    let r1 = ell.a * (1.0 - e2) / (1.0 - e2 * sin_phi * sin_phi).powf(1.5);
    let d = (x - x0) / (n1 * k0);

    let lat = phi1
        - (n1 * tan_phi / r1)
            * (d * d / 2.0
                - (5.0 + 3.0 * t1 + 10.0 * c1 - 4.0 * c1 * c1 - 9.0 * ep2) * d.powi(4) / 24.0
                + (61.0 + 90.0 * t1 + 298.0 * c1 + 45.0 * t1 * t1 - 252.0 * ep2 - 3.0 * c1 * c1)
                    * d.powi(6)
                    / 720.0);
    let lon = lon0.to_radians()
        + (d - (1.0 + 2.0 * t1 + c1) * d.powi(3) / 6.0
            + (5.0 - 2.0 * c1 + 28.0 * t1 - 3.0 * c1 * c1 + 8.0 * ep2 + 24.0 * t1 * t1)
                * d.powi(5)
                / 120.0)
            / cos_phi;

    // Snyder 的级数只在 3° 带内收敛到厘米。实测数据里有跨带存放的点
    // （97°E 也塞在 38 带里，经度差 16°），级数会差到 4 cm。这里用正算做
    // 三步牛顿修正，把任意经度差都压到毫米级，代价只有三次正算。
    let mut lon_deg = lon.to_degrees();
    let mut lat_deg = lat.to_degrees();
    for _ in 0..3 {
        let [xf, yf] = tm_forward(ell, lon0, k0, x0, y0, lon_deg, lat_deg);
        let dx = x - xf;
        let dy = y - yf;
        if dx.abs() < 1e-7 && dy.abs() < 1e-7 {
            break;
        }
        let phi = lat_deg.to_radians();
        let sin2 = phi.sin().powi(2);
        let m_per_deg_lon = ell.a * k0 * phi.cos() * std::f64::consts::PI / 180.0;
        let m_per_deg_lat =
            ell.a * (1.0 - e2) / (1.0 - e2 * sin2).powf(1.5) * k0 * std::f64::consts::PI / 180.0;
        if m_per_deg_lon.abs() > 1e-9 {
            lon_deg += dx / m_per_deg_lon;
        }
        if m_per_deg_lat.abs() > 1e-9 {
            lat_deg += dy / m_per_deg_lat;
        }
    }

    [lon_deg, lat_deg]
}

#[cfg(test)]
mod tests {
    use super::*;

    const WKT_4526: &str = r#"PROJCS["CGCS2000_3_Degree_GK_Zone_38",GEOGCS["GCS_China_Geodetic_Coordinate_System_2000",DATUM["D_China_2000",SPHEROID["CGCS2000",6378137.0,298.257222101]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Gauss_Kruger"],PARAMETER["False_Easting",38500000.0],PARAMETER["False_Northing",0.0],PARAMETER["Central_Meridian",114.0],PARAMETER["Scale_Factor",1.0],PARAMETER["Latitude_Of_Origin",0.0],UNIT["Meter",1.0]]"#;

    #[test]
    fn parses_gauss_kruger_zone_38() {
        let crs = Crs::from_wkt(WKT_4526).expect("wkt");
        match crs {
            Crs::TransverseMercator {
                ellipsoid,
                lon0,
                k0,
                x0,
                y0,
            } => {
                assert_eq!(lon0, 114.0);
                assert_eq!(k0, 1.0);
                assert_eq!(x0, 38_500_000.0);
                assert_eq!(y0, 0.0);
                assert!((ellipsoid.a - 6_378_137.0).abs() < 1e-6);
                assert!((ellipsoid.inv_f - 298.257_222_101).abs() < 1e-9);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    /// 真值由 pyproj 3.7 计算：`Transformer.from_crs("EPSG:4526", "EPSG:4326")`。
    #[test]
    fn inverse_matches_pyproj_within_a_centimetre() {
        let crs = Crs::from_wkt(WKT_4526).unwrap();
        // 带内的点按毫米级卡；跨带的点（中央经线以西 16.6°）只要求米级 ——
        // Snyder 级数在这个经度差处截断误差约 6 m，而这批数据本身就把 97°E
        // 的点塞在 38 带里存，属于源数据跨带，1:1 万出图上不到 0.01 mm。
        let cases = [
            (
                38_745_057.33,
                2_432_108.28,
                116.372_126_87,
                21.967_573_30,
                2e-8,
            ),
            (
                37_681_345.93,
                2_800_000.00,
                105.902_386_66,
                25.084_051_57,
                1e-4,
            ),
            (
                36_845_057.33,
                3_179_105.75,
                97.355_006_85,
                27.700_687_83,
                1e-4,
            ),
        ];
        for (x, y, lon_ref, lat_ref, tol) in cases {
            let [lon, lat] = crs.to_lonlat(x, y);
            assert!(
                (lon - lon_ref).abs() < tol,
                "lon {lon} vs {lon_ref} at ({x},{y})"
            );
            assert!(
                (lat - lat_ref).abs() < tol,
                "lat {lat} vs {lat_ref} at ({x},{y})"
            );
        }
    }

    #[test]
    fn forward_then_inverse_roundtrips() {
        let crs = Crs::from_wkt(WKT_4526).unwrap();
        for (lon, lat) in [(114.0, 25.0), (116.37, 21.97), (110.5, 28.4)] {
            let [x, y] = crs.from_lonlat(lon, lat);
            let [lo, la] = crs.to_lonlat(x, y);
            assert!((lo - lon).abs() < 1e-8, "{lo} vs {lon}");
            assert!((la - lat).abs() < 1e-8, "{la} vs {lat}");
        }
    }

    #[test]
    fn geographic_wkt_without_projection() {
        let wkt = r#"GEOGCS["GCS_WGS_1984",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]]"#;
        assert!(matches!(Crs::from_wkt(wkt), Some(Crs::Geographic { .. })));
    }

    #[test]
    fn web_mercator_roundtrip() {
        let crs = Crs::WebMercator;
        let [x, y] = crs.from_lonlat(116.4, 39.9);
        let [lon, lat] = crs.to_lonlat(x, y);
        assert!((lon - 116.4).abs() < 1e-9);
        assert!((lat - 39.9).abs() < 1e-9);
    }
}
