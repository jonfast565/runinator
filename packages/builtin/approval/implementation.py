def request(context, *, approval_type="generic", prompt="Approval required"):
    context.message("Approval request prepared")
    return {"approval_type": approval_type, "prompt": prompt, "metadata": {}}
