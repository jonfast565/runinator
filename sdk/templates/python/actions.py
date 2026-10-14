from typing import TypedDict
from runinator_sdk import Context, action
class Greeting(TypedDict):
    message: str
@action
def greet(context: Context, name: str) -> Greeting:
    """Greet someone by name."""
    context.message("Preparing greeting")
    return {"message": "Hello " + name}
