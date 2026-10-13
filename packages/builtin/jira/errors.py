import requests
from jira import JIRAError
from runinator_sdk import ProviderError, error_dictionary

_dictionary = error_dictionary(__file__)
CONFIG = _dictionary["CONFIG"]
REQUEST_BUILD = _dictionary["REQUEST_BUILD"]
TIMEOUT = _dictionary["TIMEOUT"]
CONNECT = _dictionary["CONNECT"]
REQUEST = _dictionary["REQUEST"]
HTTP_ERROR = _dictionary["HTTP_ERROR"]
INVALID_PARAMS = _dictionary["INVALID_PARAMS"]
UNSUPPORTED_ACTION = _dictionary["UNSUPPORTED_ACTION"]
IO_ERROR = _dictionary["IO_ERROR"]
MISSING_OPERATION_KEY = _dictionary["MISSING_OPERATION_KEY"]
POLL_INCOMPLETE = _dictionary["POLL_INCOMPLETE"]


def translate(error):
    if isinstance(error, ProviderError):
        return error
    if isinstance(error, (TimeoutError, requests.Timeout)):
        return TIMEOUT.error(error)
    if isinstance(error, requests.ConnectionError):
        return CONNECT.error(error)
    if isinstance(error, JIRAError):
        return HTTP_ERROR.error(error)
    if isinstance(error, requests.RequestException):
        return REQUEST.error(error)
    if isinstance(error, OSError):
        return IO_ERROR.error(error)
    if isinstance(error, (ValueError, TypeError, KeyError)):
        return INVALID_PARAMS.error(error)
    return None
