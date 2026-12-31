"""Constants for the Bugzilla tests."""

REQUIRED_FIELDS_WITH_DEFAULTS = [
    "os",
    "platform",
    "priority",
    "severity",
    "version",
]

REQUIRED_FIELDS_WITHOUT_DEFAULTS = {
    "component": "TestComponent",
    "description": "description",
    "product": "TestProduct",
    "summary": "summary",
}

REQUIRED_FIELDS = REQUIRED_FIELDS_WITH_DEFAULTS + list(REQUIRED_FIELDS_WITHOUT_DEFAULTS)

# service response data for custom fields support
CUSTOM_FIELDS_RESPONSE = {
    "fields": [
        {"id": 1, "name": "cf_field1", "display_name": "Field 1", "is_custom": True},
        {"id": 2, "name": "cf_field2", "display_name": "Field 2", "is_custom": True},
        {"id": 3, "name": "cf_str", "display_name": "Str", "is_custom": True},
        {"id": 4, "name": "cf_int", "display_name": "Int", "is_custom": True},
        {"id": 5, "name": "cf_list", "display_name": "List", "is_custom": True},
        {"id": 6, "name": "cf_clear", "display_name": "Clear", "is_custom": True},
    ]
}
