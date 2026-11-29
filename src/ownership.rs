//! Comprobador de propiedad, préstamos y duración de referencias.
//!
//! Diseño en `docs/MODELO_MEMORIA.md`: cada valor con recursos tiene un
//! propietario; se permite cualquier número de préstamos de solo lectura
//! o un préstamo mutable exclusivo, nunca ambos a la vez.
//! Implementación: Etapa 2 (Frontend seguro).
