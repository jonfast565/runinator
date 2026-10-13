from runinator_sdk import ProviderError, error_dictionary

_dictionary = error_dictionary(__file__)
UNSUPPORTED_CALL = _dictionary["UNSUPPORTED_CALL"]
DYNAMO_TIMEOUT = _dictionary["DYNAMO_TIMEOUT"]
MISSING_KEY_CONDITION = _dictionary["MISSING_KEY_CONDITION"]
MISSING_PARTIQL_STATEMENT = _dictionary["MISSING_PARTIQL_STATEMENT"]
INVALID_ATTRIBUTE_VALUE = _dictionary["INVALID_ATTRIBUTE_VALUE"]
CANCELED = _dictionary["CANCELED"]
CREDENTIAL_EXPORT_TIMEOUT = _dictionary["CREDENTIAL_EXPORT_TIMEOUT"]


def translate(error):
    if isinstance(error, ProviderError):
        return error
    if isinstance(error, TimeoutError):
        return DYNAMO_TIMEOUT.error(error)
    if isinstance(error, InterruptedError):
        return CANCELED.error(error)
    if isinstance(error, (ValueError, TypeError, KeyError)):
        return INVALID_ATTRIBUTE_VALUE.error(error)
    return None
