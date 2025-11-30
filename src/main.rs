use std::collections::HashMap;
use std::path::PathBuf;

use chrono::{Datelike, Duration, NaiveDate, Utc, Weekday};
use clap::Parser;
use image::{Rgba, RgbaImage};
use rusqlite::{params, Connection};
use shellexpand::tilde;

#[derive(Parser)]
struct Args {
    /// Path to Atuin sqlite DB (default: `~/.local/share/atuin/db.sqlite`)
    #[arg(short, long)]
    db: Option<String>,

    /// Table name containing history (default: history)
    #[arg(short = 't', long, default_value = "history")]
    table: String,

    /// Time column name (default: created_at)
    #[arg(short = 'c', long, default_value = "timestamp")]
    time_col: String,

    /// Output PNG path
    #[arg(short, long, default_value = "heatmap.png")]
    out: String,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();

    // default db path
    let db_path = args
        .db
        .unwrap_or_else(|| "~/.local/share/atuin/history.db".to_string());
    let db_path = tilde(&db_path).into_owned();
    let db_path = PathBuf::from(db_path);

    let conn = Connection::open(db_path)?;

    // collect counts per date for last 365 days
    let today = Utc::now().date_naive();
    let start_day = today - Duration::days(364); // inclusive
    let mut counts: HashMap<NaiveDate, usize> = HashMap::new();

    let start_day_start = start_day
        .and_hms_opt(0, 0, 0)
        .ok_or("failed to build start day timestamp")?;
    let next_day = today
        .succ_opt()
        .ok_or("failed to compute upper bound for query")?;
    let next_day_start = next_day
        .and_hms_opt(0, 0, 0)
        .ok_or("failed to build end day timestamp")?;
    let start_ts = start_day_start.and_utc().timestamp_nanos_opt().ok_or("start timestamp overflow")?;
    let end_ts = next_day_start.and_utc().timestamp_nanos_opt().ok_or("end timestamp overflow")?;

    let sql = format!(
        "SELECT date({col} / 1000000000, 'unixepoch') AS day, COUNT(*) \
         FROM {table} \
         WHERE {col} >= ?1 AND {col} < ?2 \
         GROUP BY day",
        col = args.time_col,
        table = args.table
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(params![start_ts, end_ts])?;

    while let Some(row) = rows.next()? {
        let day_str: String = row.get(0)?;
        let count: i64 = row.get(1)?;
        let date = NaiveDate::parse_from_str(&day_str, "%Y-%m-%d")?;
        counts.insert(date, count as usize);
    }

    // Prepare grid: weeks as columns, weekdays as rows (Sunday..Saturday)
    // Find the Sunday on or before start_day
    let start_weekday = start_day.weekday();
    let days_back_to_sunday = match start_weekday {
        Weekday::Sun => 0,
        wd => wd.num_days_from_sunday() as i64,
    };
    let grid_start = start_day - Duration::days(days_back_to_sunday);
    let total_days = (today - grid_start).num_days() + 1;
    let weeks = ((total_days as f64) / 7.0).ceil() as usize;

    // Build a vector of counts per day for the grid range
    let mut grid_counts: Vec<usize> = Vec::with_capacity(weeks * 7);
    for w in 0..weeks {
        for weekday in 0..7 {
            let day = grid_start + Duration::days((w * 7 + weekday) as i64);
            if day >= start_day && day <= today {
                let c = *counts.get(&day).unwrap_or(&0);
                grid_counts.push(c);
            } else {
                grid_counts.push(0);
            }
        }
    }

    // Determine color levels (5 colors: 0..4)
    let max_count = *counts.values().max().unwrap_or(&0) as f64;
    // thresholds: 0 => level0, >0 <= t1 => level1, <=t2 => level2, <=t3 => level3, else level4
    let t1 = (max_count * 0.2).ceil();
    let t2 = (max_count * 0.4).ceil();
    let t3 = (max_count * 0.7).ceil();

    // GitHub-style colors: empty, level1..level4
    let colors: [Rgba<u8>; 5] = [
        Rgba([235, 237, 240, 255]), // #ebedf0
        Rgba([155, 233, 168, 255]), // #9be9a8
        Rgba([64, 196, 99, 255]),   // #40c463
        Rgba([48, 161, 78, 255]),   // #30a14e
        Rgba([33, 110, 57, 255]),   // #216e39
    ];

    // Image layout
    let cell = 12u32;
    let padding = 4u32; // between cells horizontally
    let vpad = 4u32; // between cells vertically
    let left_margin = 10u32;
    let top_margin = 10u32;

    let img_width = left_margin + (weeks as u32) * (cell + padding) + 10;
    let img_height = top_margin + 7 * (cell + vpad) + 10;

    let mut img = RgbaImage::new(img_width, img_height);
    // fill background transparent
    for pixel in img.pixels_mut() {
        *pixel = Rgba([0, 0, 0, 0]);
    }

    for w in 0..weeks {
        for weekday in 0..7 {
            let idx = w * 7 + weekday;
            let c = grid_counts[idx];
            let level = if c == 0 {
                0
            } else if (c as f64) <= t1 && t1 > 0.0 {
                1
            } else if (c as f64) <= t2 && t2 > 0.0 {
                2
            } else if (c as f64) <= t3 && t3 > 0.0 {
                3
            } else {
                4
            };
            let color = colors[level];

            let x = left_margin + (w as u32) * (cell + padding);
            let y = top_margin + (weekday as u32) * (cell + vpad);

            for px in x..(x + cell) {
                for py in y..(y + cell) {
                    if px < img_width && py < img_height {
                        img.put_pixel(px, py, color);
                    }
                }
            }
        }
    }

    img.save(&args.out)?;
    println!("Saved heatmap to {}", args.out);
    Ok(())
}
