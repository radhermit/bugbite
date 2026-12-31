# bugbite-python

## 0.0.19 - 2026-12-31

### Added

- bugzilla: Add history() support.
- bugzilla: Add attachment.get() support.
- bugzilla: Add attachment.create() support.
- bugzilla: Add attachment.update() support.
- bugzilla: Add `flags` parameter for create() and update().
- bugzilla: Support humanized custom field names via `custom_fields` parameter
  for both create() and update().
- Support key_command and password_command for service auth.
- Support saving request parameters to templates.
- Support all auth and client service parameters as keyword arguments for
  service creation.

## 0.0.2 - 2026-12-13

### Added

- Add context manager support for clients.
- Implement `__repr__()` and `__str__()` for clients.
- Add Config.load() support to load connections from target paths.
- Add context manager support for stream types.

## 0.0.1 - 2026-12-08

- Initial release of `bugbite` Python bindings.
