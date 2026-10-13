import httpx
from runinator_sdk import ProviderError, error_dictionary

_dictionary = error_dictionary(__file__)
INVALID_PARAMS = _dictionary["INVALID_PARAMS"]
FORBIDDEN_TARGET = _dictionary["FORBIDDEN_TARGET"]
REQUEST_FAILED = _dictionary["REQUEST_FAILED"]
UNEXPECTED_STATUS = _dictionary["UNEXPECTED_STATUS"]
INVALID_RESPONSE = _dictionary["INVALID_RESPONSE"]


def translate(error):
    if isinstance(error, ProviderError):
        return error
    if isinstance(error, httpx.HTTPError):
        return REQUEST_FAILED.error(error)
    if isinstance(error, (ValueError, TypeError, KeyError)):
        return INVALID_PARAMS.error(error)
    return None
