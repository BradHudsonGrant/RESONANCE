use std::sync::PoisonError;

use resonance_core::inspector::{MAX_WIDTH_PX, MIN_WIDTH_PX};

use crate::Api;
use crate::command::InspectorWidth;
use crate::error::ApiError;

impl Api {
    pub(crate) fn inspector_width(&self) -> Result<InspectorWidth, ApiError> {
        self.core
            .library
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .inspector_width()
            .map(described)
            .map_err(ApiError::library_unreadable)
    }

    pub(crate) fn set_inspector_width(
        &self,
        width_px: Option<u16>,
    ) -> Result<InspectorWidth, ApiError> {
        let mut library = self
            .core
            .library
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        library
            .save_inspector_width(width_px)
            .and_then(|()| library.inspector_width())
            .map(described)
            .map_err(ApiError::library_unreadable)
    }
}

fn described(width_px: Option<u16>) -> InspectorWidth {
    InspectorWidth {
        width_px,
        min_width_px: MIN_WIDTH_PX,
        max_width_px: MAX_WIDTH_PX,
    }
}
