from runinator_sdk import ProviderError, error_dictionary
from slack_sdk.errors import SlackApiError, SlackClientError

_dictionary = error_dictionary(__file__)
INVALID_PARAMS = _dictionary["INVALID_PARAMS"]
UNSUPPORTED_ACTION = _dictionary["UNSUPPORTED_ACTION"]
HTTP_ERROR = _dictionary["HTTP_ERROR"]
INVALID_JSON = _dictionary["INVALID_JSON"]
API_ERROR = _dictionary["API_ERROR"]


def translate(error):
    if isinstance(error, ProviderError):
        return error
    if isinstance(error, SlackApiError):
        return (HTTP_ERROR if error.response.status_code >= 300 else API_ERROR).error(
            error.response.get("error", str(error))
        )
    if isinstance(error, SlackClientError):
        return HTTP_ERROR.error(error)
    if isinstance(error, (ValueError, TypeError, KeyError)):
        return INVALID_PARAMS.error(error)
    return None
