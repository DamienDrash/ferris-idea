//! Screen sizes of the preview (`SPEC-0396` behaviours 8 to 10): how wide the page is, how much smaller it is drawn and
//! where in the page a point of the picture lies.

/// The smallest and the largest side of an own size, in points.
pub const SIDES: (u32, u32) = (200, 3840);

/// A size a person can choose. The names a person reads are the window's (`SPEC-0369`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Size {
    /// The space there is.
    #[default]
    Fit,
    /// 390 x 844.
    Phone,
    /// 360 x 640.
    SmallPhone,
    /// 820 x 1180.
    Tablet,
    /// 1280 x 800.
    Laptop,
    /// 1920 x 1080.
    Desktop,
    /// Width and height as typed.
    Own(u32, u32),
}

impl Size {
    /// The choices in their order; an own size comes after them.
    pub const CHOICES: [Self; 6] = [
        Self::Fit,
        Self::Phone,
        Self::SmallPhone,
        Self::Tablet,
        Self::Laptop,
        Self::Desktop,
    ];

    /// The page's width and height in a space of that many points; `turned` exchanges them, but not those of the space.
    pub fn page(self, space: (f64, f64), turned: bool) -> (u32, u32) {
        let side = |n: u32| n.clamp(SIDES.0, SIDES.1);
        let (w, h) = match self {
            // A space's fraction of a point is not the page's.
            Self::Fit => return (side(space.0.max(0.) as u32), side(space.1.max(0.) as u32)),
            Self::Phone => (390, 844),
            Self::SmallPhone => (360, 640),
            Self::Tablet => (820, 1180),
            Self::Laptop => (1280, 800),
            Self::Desktop => (1920, 1080),
            Self::Own(w, h) => (side(w), side(h)),
        };
        if turned { (h, w) } else { (w, h) }
    }
}

/// Where and how large the page is drawn in its space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown {
    /// The page's size in its own points.
    pub page: (u32, u32),
    /// At most 1: nothing is drawn larger than it is.
    pub scale: f64,
    /// The upper left corner in the space.
    pub at: (f64, f64),
}

impl Shown {
    /// The page as a whole, in the middle of the space and from its top.
    pub fn new(page: (u32, u32), space: (f64, f64)) -> Self {
        let (w, h) = (f64::from(page.0.max(1)), f64::from(page.1.max(1)));
        let scale = (space.0 / w).min(space.1 / h).clamp(0.01, 1.);
        let left = ((space.0 - w * scale) / 2.).max(0.);
        Self {
            page,
            scale,
            at: (left, 0.),
        }
    }

    /// The percentage beside the size; 100 only when it is.
    pub fn percent(&self) -> u32 {
        if self.scale >= 1. {
            100
        } else {
            ((self.scale * 100.).round() as u32).clamp(1, 99)
        }
    }

    /// The point of the page under a point of the space, or none beside the page.
    pub fn to_page(&self, at: (f64, f64)) -> Option<(f64, f64)> {
        let (x, y) = (
            (at.0 - self.at.0) / self.scale,
            (at.1 - self.at.1) / self.scale,
        );
        let inside = x >= 0. && y >= 0. && x < f64::from(self.page.0) && y < f64::from(self.page.1);
        inside.then_some((x, y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_has_its_width_and_turns() {
        let space = (700.5, 500.);
        let page = |s: Size, turned| s.page(space, turned);
        assert_eq!(page(Size::Phone, false), (390, 844));
        assert_eq!(page(Size::Phone, true), (844, 390));
        assert_eq!(page(Size::Fit, true), (700, 500), "the space is not turned");
        assert_eq!(page(Size::Own(10, 9999), false), SIDES);
        assert_eq!(Size::Fit.page((20., -1.), false), (200, 200));
        let widths = Size::CHOICES.map(|s| page(s, false).0);
        assert_eq!(widths, [700, 390, 360, 820, 1280, 1920]);
    }

    /// `SPEC-0396` AK-7 without the engine: the point under the mouse at every scale.
    #[test]
    fn a_click_meets_what_is_seen() {
        let half = Shown::new((1280, 800), (700., 400.));
        assert_eq!((half.scale, half.percent()), (0.5, 50));
        assert_eq!(half.at, (30., 0.));
        assert_eq!(half.to_page((30., 0.)), Some((0., 0.)));
        assert_eq!(half.to_page((130., 200.)), Some((200., 400.)));
        assert_eq!(half.to_page((29., 10.)), None);
        assert_eq!(half.to_page((670., 10.)), None);
        let whole = Shown::new((390, 844), (1000., 2000.));
        assert_eq!((whole.scale, whole.percent()), (1., 100), "never larger");
        assert_eq!(Shown::new((1000, 100), (999., 100.)).percent(), 99);
        assert_eq!(Shown::new((1000, 100), (0., 0.)).percent(), 1);
    }
}
