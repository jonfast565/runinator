import requests
from github import GithubException
from runinator_sdk import ProviderError, error_dictionary

_dictionary = error_dictionary(__file__)
INVALID_PARAMS = _dictionary["INVALID_PARAMS"]
INVALID_JSON = _dictionary["INVALID_JSON"]
HTTP_ERROR = _dictionary["HTTP_ERROR"]
UNSUPPORTED_ACTION = _dictionary["UNSUPPORTED_ACTION"]
MISSING_REVIEWERS = _dictionary["MISSING_REVIEWERS"]
MISSING_OPERATION_KEY = _dictionary["MISSING_OPERATION_KEY"]
REVISION_MISMATCH = _dictionary["REVISION_MISMATCH"]
MISSING_AUTHENTICATION = _dictionary["MISSING_AUTHENTICATION"]
CONFLICTING_AUTHENTICATION = _dictionary["CONFLICTING_AUTHENTICATION"]
POLL_INCOMPLETE = _dictionary["POLL_INCOMPLETE"]
COMMAND_FAILED = _dictionary["COMMAND_FAILED"]


def translate(error):
    if isinstance(error, ProviderError):
        return error
    if isinstance(error, (GithubException, requests.RequestException)):
        return HTTP_ERROR.error(error)
    if isinstance(error, RuntimeError):
        return COMMAND_FAILED.error(error)
    if isinstance(error, (ValueError, TypeError, KeyError)):
        return INVALID_PARAMS.error(error)
    return None
