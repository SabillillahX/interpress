//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-platform/src/capture/mod.rs
//! Frame capture and diffing

use fluentread_core::traits::CapturedFrame;
use image::{DynamicImage, ImageBuffer, Rgba};
use std::time::Instant;

pub struct FrameDiffer {
    last_frame: Option<Vec<u8>>,
    last_hash: Option<u64>,
    width: u32,
    height: u32,
    stride: u32,
}

impl FrameDiffer {
    pub fn new() -> Self {
        Self {
            last_frame: None,
            last_hash: None,
            width: 0,
            height: 0,
            stride: 0,
        }
    }

    pub fn diff(&mut self, frame: &CapturedFrame) -> FrameDiffResult {
        let start = Instant::now();

        let hash = self.compute_hash(&frame.data);

        if self.last_hash == Some(hash) {
            return FrameDiffResult {
                changed: false,
                changed_regions: Vec::new(),
                diff_time_ms: start.elapsed().as_millis() as u64,
            };
        }

        let changed_regions = if let Some(last_frame) = &self.last_frame {
            self.compute_changed_regions(last_frame, &frame.data, frame.width, frame.height)
        } else {
            vec![(0, 0, frame.width, frame.height)]
        };

        self.last_frame = Some(frame.data.clone());
        self.last_hash = Some(hash);
        self.width = frame.width;
        self.height = frame.height;
        self.stride = frame.stride;

        FrameDiffResult {
            changed: !changed_regions.is_empty(),
            changed_regions,
            diff_time_ms: start.elapsed().as_millis() as u64,
        }
    }

    fn compute_hash(&self, data: &[u8]) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut hasher = DefaultHasher::new();
        data.hash(&mut hasher);
        hasher.finish()
    }

    fn compute_changed_regions(
        &self,
        old: &[u8],
        new: &[u8],
        width: u32,
        height: u32,
    ) -> Vec<(i32, i32, u32, u32)> {
        // Simplified: compare in 64x64 blocks
        let block_size: u32 = 64;
        let mut regions = Vec::new();

        let mut by: u32 = 0;
        while by < height {
            let mut bx: u32 = 0;
            while bx < width {
                let bw = block_size.min(width - bx);
                let bh = block_size.min(height - by);

                let mut changed = false;
                for y in by..by + bh {
                    let row_start = (y * self.stride + bx * 4) as usize;
                    let row_end = row_start + (bw * 4) as usize;
                    if row_end <= old.len() && row_end <= new.len() {
                        if &old[row_start..row_end] != &new[row_start..row_end] {
                            changed = true;
                            break;
                        }
                    }
                }

                if changed {
                    regions.push((bx as i32, by as i32, bw, bh));
                }
                bx += block_size;
            }
            by += block_size;
        }

        // Merge adjacent regions
        self.merge_regions(regions)
    }

    fn merge_regions(&self, mut regions: Vec<(i32, i32, u32, u32)>) -> Vec<(i32, i32, u32, u32)> {
        if regions.is_empty() {
            return regions;
        }

        // Simple merge: combine overlapping/adjacent regions
        let mut merged = Vec::new();
        regions.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));

        let mut current = regions[0];
        for region in regions[1..].iter() {
            if self.regions_adjacent(&current, region) {
                current = self.merge_two_regions(&current, region);
            } else {
                merged.push(current);
                current = *region;
            }
        }
        merged.push(current);

        merged
    }

    fn regions_adjacent(&self, a: &(i32, i32, u32, u32), b: &(i32, i32, u32, u32)) -> bool {
        let a_right = a.0 + a.2 as i32;
        let a_bottom = a.1 + a.3 as i32;
        let b_right = b.0 + b.2 as i32;
        let b_bottom = b.1 + b.3 as i32;

        // Check if they overlap or are adjacent (within 10 pixels)
        let horiz_overlap = a.0 <= b_right + 10 && b.0 <= a_right + 10;
        let vert_overlap = a.1 <= b_bottom + 10 && b.1 <= a_bottom + 10;

        horiz_overlap && vert_overlap
    }

    fn merge_two_regions(
        &self,
        a: &(i32, i32, u32, u32),
        b: &(i32, i32, u32, u32),
    ) -> (i32, i32, u32, u32) {
        let left = a.0.min(b.0);
        let top = a.1.min(b.1);
        let right = (a.0 + a.2 as i32).max(b.0 + b.2 as i32);
        let bottom = (a.1 + a.3 as i32).max(b.1 + b.3 as i32);

        (left, top, (right - left) as u32, (bottom - top) as u32)
    }
}

#[derive(Debug, Clone)]
pub struct FrameDiffResult {
    pub changed: bool,
    pub changed_regions: Vec<(i32, i32, u32, u32)>,
    pub diff_time_ms: u64,
}

pub fn crop_frame(frame: &CapturedFrame, x: i32, y: i32, width: u32, height: u32) -> CapturedFrame {
    let x = x.max(0) as u32;
    let y = y.max(0) as u32;
    let width = width.min(frame.width - x);
    let height = height.min(frame.height - y);

    let mut cropped = Vec::with_capacity((width * height * 4) as usize);

    for row in y..y + height {
        let start = (row * frame.stride + x * 4) as usize;
        let end = start + (width * 4) as usize;
        if end <= frame.data.len() {
            cropped.extend_from_slice(&frame.data[start..end]);
        }
    }

    CapturedFrame {
        data: cropped,
        width,
        height,
        stride: width * 4,
        format: frame.format,
        timestamp: frame.timestamp,
    }
}
